//! Workholding library slice 42b: the editor of one of the user's own
//! entries, in the detail card's place (flow v2 2.4: the list stays, so the
//! user sees which entry is open). It edits the name, the note and, for a
//! vise, a plate or an accessory, its figures. It is a library file edit:
//! "Save" writes the file (the figures held to their law first), "Close
//! editor" drops the draft. Nothing here changes the document.
//! Provenance: our own form over `camcraft_app::fixture_library` and the
//! SolidCraft kit's fields; no HSMWorks material involved.

use egui::Ui;
use solidcraft_ui_kit::{StatusTone, Text, status_line, text, text_field};

use camcraft_app::fixture_library::{self, ItemKind, LibraryError, LibraryItem, check_item};
use camcraft_app::units::Unit;

use super::rows::{Entry, What};
use crate::egui_app::fields::num_row;
use crate::egui_app::layout::{button, prop_row};
use crate::state::State;

/// The entry open in the editor.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// The name in the file now.
    pub was: String,
    pub name: String,
    pub note: String,
    /// The figures; `None` for a saved mesh (name and note only).
    pub kind: Option<ItemKind>,
    /// Why the last Save was refused.
    pub error: Option<String>,
}

impl Draft {
    #[must_use]
    pub fn of(e: &Entry) -> Self {
        let kind = match &e.what {
            What::Item(k) => Some(k.clone()),
            What::Mesh { .. } => None,
        };
        Self { was: e.name.clone(), name: e.name.clone(), note: e.note.clone().unwrap_or_default(), kind, error: None }
    }
}

/// What the user asked for.
enum Act {
    Save,
    Close,
}

/// Draw the editor of `d`.
pub(super) fn draw(ui: &mut Ui, state: &mut State) {
    let u = state.units();
    let Some(d) = state.workholding.editor.as_mut() else { return };
    let mut act = None;
    text(ui, &format!("Edit {}", d.was), Text::Heading("workholding-editor"));
    prop_row(ui, "Name", |ui| text_field(ui, &mut d.name, "Name"));
    prop_row(ui, "Note", |ui| text_field(ui, &mut d.note, "A note for this item"));
    match d.kind.as_mut() {
        Some(ItemKind::Vise(p)) => figures(ui, u, vec![("Jaw width", &mut p.jaw_width), ("Jaw height", &mut p.jaw_height), ("Opens", &mut p.max_opening), ("Length", &mut p.length), ("Width", &mut p.width), ("Base height", &mut p.base_height)]),
        Some(ItemKind::Plate(p)) => figures(ui, u, vec![("Length", &mut p.length), ("Width", &mut p.width), ("Thickness", &mut p.thickness), ("Pitch X", &mut p.pitch_x), ("Pitch Y", &mut p.pitch_y)]),
        Some(ItemKind::Accessory(a)) => figures(ui, u, a.dims_mut().into_iter().map(|dim| (dim.label, dim.value)).collect()),
        Some(ItemKind::Setup(st)) => figures(ui, u, st.above_jaws.as_mut().map(|a| ("Over the jaws", a)).into_iter().collect()),
        None => {}
    }
    if let Some(why) = &d.error {
        status_line(ui, why, StatusTone::Error);
    }
    ui.horizontal(|ui| {
        if button(ui, "Save").clicked() {
            act = Some(Act::Save);
        }
        if button(ui, "Close editor").clicked() {
            act = Some(Act::Close);
        }
    });
    match act {
        Some(Act::Save) => save(state),
        Some(Act::Close) => state.workholding.editor = None,
        None => {}
    }
}

fn figures(ui: &mut Ui, u: Unit, rows: Vec<(&str, &mut f64)>) {
    for (label, v) in rows {
        prop_row(ui, label, |ui| num_row(ui, u, v));
    }
}

/// Save: the entry under its (new) name, the figures held to their law
/// first; a new name that the library holds already is refused by name.
fn save(state: &mut State) {
    let Some(d) = state.workholding.editor.clone() else { return };
    let name = d.name.trim().to_owned();
    let note = Some(d.note.trim().to_owned()).filter(|n| !n.is_empty());
    let done = state.fixture_library_path().and_then(|path| {
        let change = fixture_library::change_library(&path, |lib| {
            if name != d.was && lib.has(&name) {
                return Err(LibraryError::Exists(vec![name.clone()]));
            }
            match &d.kind {
                Some(kind) => {
                    let item = LibraryItem { name: name.clone(), note, kind: kind.clone() };
                    check_item(&item).map_err(LibraryError::Refused)?;
                    lib.items.retain(|e| e.name != d.was);
                    lib.items.push(item);
                }
                None => {
                    let f = lib.fixtures.iter_mut().find(|f| f.name == d.was).ok_or_else(|| LibraryError::NotFound(d.was.clone()))?;
                    f.name.clone_from(&name);
                    f.note = note;
                }
            }
            Ok(())
        });
        change.map_err(|e| e.to_string())
    });
    match done {
        Ok(()) => {
            state.workholding.editor = None;
            // Slice 42c: a renamed item keeps its star.
            let (was, now) = (format!("mine:{}", d.was), format!("mine:{name}"));
            if was != now && state.session_prefs.library.fixture_is_favorite(&was) {
                state.session_prefs.library.toggle_fixture(&was);
                state.session_prefs.library.star_fixture(&now);
                state.persist_prefs();
            }
            super::actions::finish(state, Ok(format!("Saved {name}")), Some(&name));
        }
        Err(why) => {
            if let Some(e) = state.workholding.editor.as_mut() {
                e.error = Some(why);
            }
        }
    }
}
