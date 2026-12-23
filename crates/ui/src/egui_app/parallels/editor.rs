//! A window's copy of the user's fixture-library parallels and a separate
//! editing draft. Provenance: CamCraft fixture library and kit field seams.
use std::path::PathBuf;
use std::time::SystemTime;

use camcraft_app::fixture_library::{self, ParallelSize};
use camcraft_app::units::{self, Unit};
use egui::{Id, Ui};
use solidcraft_ui_kit::Action;

use super::super::{fields, kit_window, layout};
use super::short;

type Source = Result<PathBuf, String>;
type Stamp = (Source, Option<(SystemTime, u64)>);

#[derive(Default)]
pub(crate) struct Set {
    stamp: Option<Stamp>,
    pub(super) rows: Vec<ParallelSize>,
    pub(super) starter: bool,
    pub(super) error: Option<String>,
    draft: Option<Draft>,
}

impl Set {
    /// An unchanged file costs one metadata check, independent of job size.
    /// A draft keeps its own earlier snapshot for the checked write.
    pub(in crate::egui_app) fn refresh(&mut self, path: Source) {
        let file = path.as_ref().ok().and_then(|p| {
            let m = p.metadata().ok()?;
            Some((m.modified().ok()?, m.len()))
        });
        let stamp = (path, file);
        if self.stamp.as_ref() == Some(&stamp) {
            return;
        }
        let _span = crate::frame_cost::span("parallel_library");
        let read = stamp.0.clone().and_then(|p| fixture_library::load_library(&p).map_err(|e| e.to_string()));
        self.stamp = Some(stamp);
        match read {
            Ok(lib) => {
                self.error = None;
                self.starter = lib.parallels.is_none();
                self.rows = lib.parallels.unwrap_or_else(fixture_library::starter_parallels);
            }
            Err(why) => {
                self.error = Some(why);
                self.starter = false;
                self.rows.clear();
            }
        }
    }

    pub(in crate::egui_app) fn editing(&self) -> bool {
        self.draft.is_some()
    }

    pub(in crate::egui_app) fn edit(&mut self, unit: Unit) {
        if self.draft.is_some() {
            return;
        }
        let Some((Ok(path), _)) = &self.stamp else { return };
        self.draft = Some(Draft {
            path: path.clone(),
            unit,
            seen: (!self.starter).then(|| self.rows.clone()),
            rows: self.rows.iter().map(|&p| Row::new(unit, p)).collect(),
            error: None,
        });
    }

    /// The fixed footer stays reachable even with a long list.
    pub(crate) fn window(&mut self, ctx: &egui::Context) -> bool {
        let Some(d) = &mut self.draft else { return false };
        let (close, action) = kit_window::dialog(
            ctx,
            Id::unique("my-parallels"),
            ("folder", "My parallels"),
            408.0,
            ("Save", "Cancel", Some("Add")),
            true,
            |ui| d.table(ui),
        );
        if close || matches!(action, Action::Cancel) {
            self.draft = None;
        } else if matches!(action, Action::Apply) {
            d.rows.push(Row::default());
            d.error = None;
        } else if matches!(action, Action::Ok) {
            match d.save() {
                Ok(()) => {
                    self.draft = None;
                    self.stamp = None;
                }
                Err(why) => d.error = Some(why),
            }
        }
        true
    }
}

struct Draft {
    path: PathBuf,
    unit: Unit,
    seen: Option<Vec<ParallelSize>>,
    rows: Vec<Row>,
    error: Option<String>,
}

#[derive(Default)]
struct Row {
    text: [String; 3],
    original: [Option<f64>; 3],
}

impl Row {
    fn new(unit: Unit, size: ParallelSize) -> Self {
        let original = [Some(size.height), Some(size.thickness), size.length];
        let text = original.map(|v| v.map(|mm| short(mm, unit)).unwrap_or_default());
        Self { text, original }
    }

    fn size(&self, unit: Unit) -> Result<ParallelSize, String> {
        let value = |i: usize, field: &str| {
            let text = self.text[i].trim();
            // The unedited inch display is rounded. Keep the user's exact steel.
            if let Some(mm) = self.original[i].filter(|&mm| short(mm, unit) == text) {
                return Ok(mm);
            }
            solidcraft_ui_kit::parse_number(text)
                .map(|v| units::from_display(v, unit))
                .ok_or_else(|| format!("Enter a number for {field}."))
        };
        Ok(ParallelSize {
            height: value(0, "height")?,
            thickness: value(1, "thickness")?,
            length: if self.text[2].trim().is_empty() { None } else { Some(value(2, "length")?) },
        })
    }
}

const HEADERS: [&str; 3] = ["Height", "Thickness", "Length"];

impl Draft {
    fn table(&mut self, ui: &mut Ui) {
        let u = self.unit;
        if self.seen.is_none() {
            layout::note(ui, super::EXAMPLE);
        }
        layout::note(ui, format!("Dimensions ({}). Blank length uses {} {}.", u.suffix(), short(6.0 * 25.4, u), u.suffix()));
        if let Some(why) = &self.error {
            super::super::error_text::error_text(ui, ui.visuals().error_fg_color, why);
        }
        let mut remove = None;
        let mut changed = false;
        egui::Grid::new("parallel-sizes").min_col_width(76.0).spacing([8.0, 3.0]).show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            for label in HEADERS {
                layout::list_row(ui, label);
            }
            ui.end_row();
            for (i, row) in self.rows.iter_mut().enumerate() {
                let n = i.saturating_add(1);
                for (text, header) in row.text.iter_mut().zip(HEADERS) {
                    let r =
                        ui.allocate_ui(egui::vec2(88.0, 24.0), |ui| solidcraft_ui_kit::text_field_reserving(ui, text, "", 0.0).1).inner;
                    changed |= fields::named(r, &format!("{header} {n}")).changed();
                }
                if layout::small_button(ui, "Remove").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = remove {
            self.rows.remove(i);
        }
        if changed || remove.is_some() {
            self.error = None;
        }
    }

    fn save(&self) -> Result<(), String> {
        let rows = self
            .rows
            .iter()
            .enumerate()
            .map(|(i, row)| row.size(self.unit).map_err(|e| format!("Row {}: {e}", i.saturating_add(1))))
            .collect::<Result<Vec<_>, _>>()?;
        fixture_library::save_parallels(&self.path, self.seen.as_deref(), rows).map_err(|e| e.to_string())
    }
}
