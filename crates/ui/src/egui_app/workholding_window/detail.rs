//! Workholding library slice 42b: the detail card of the Workholding
//! window: the heading, one about line ("Shipped · Vise · mm"), then the
//! entry's figures in kit sections of value rows, and a top view to scale
//! at the right (`top_view`). It reads the entry and queues nothing.
//! Provenance: our own layout over the SolidCraft kit's sections and value
//! rows (flow v2 2.1, workholding DESIGN 3); no HSMWorks material involved.

use egui::Ui;
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{CheckStatus, Text, check_status_line, section, text, value_row};

use camcraft_app::commands::vise_turn_place::FitTurn;

use camcraft_app::fixture_library::ItemKind;
use camcraft_app::units::{Unit, len};
use camcraft_app::vise::ViseStyle;

use super::add;
use super::rows::{Entry, What};
use super::top_view;
use crate::state::State;

/// What the card says with nothing picked.
pub(crate) const NOTHING: &str = "Select an item to see its figures.";
/// The width of the top view at the right of the card.
const VIEW_W: f32 = 180.0;

/// Draw the card's content for the selected entry.
pub(super) fn draw(ui: &mut Ui, state: &mut State, setup: &str) {
    let Some(e) = add::selected(state).cloned() else {
        text(ui, NOTHING, Text::Note("workholding-nothing"));
        return;
    };
    let u = state.units();
    let t = Tokens::get();
    text(ui, &e.name, Text::Heading("workholding-name"));
    let source = if e.shipped { "Shipped" } else { "My fixtures" };
    text(ui, &format!("{source} · {} · {}", e.kind_word(), u.suffix()), Text::Note("workholding-about"));
    if let Some(note) = &e.note {
        text(ui, note, Text::Note("workholding-note"));
    }
    let mut held = None;
    if let (What::Item(ItemKind::Accessory(a)), Some(b)) = (&e.what, super::library::stock_of(state))
        && let Some(h) = camcraft_app::accessory::shank::of(a)
    {
        // Slice 42k: a fact, no verdict: a shank takes any stock.
        let shown = |v: f64| crate::egui_app::stock_info::shown_len(v, u);
        let (along, across) = (b.max.x - b.min.x, b.max.y - b.min.y);
        let words = format!("{} × {}", shown(along), shown(across));
        text(ui, &format!("Stock {words} on the end of a Ø{} shank", mm(h.shank_diameter, u)), Text::Note("workholding-shank"));
        held = Some(top_view::Held { along, across, turned: false, words });
    }
    if let Some((fit, w)) = super::rows::fit_of(&e, super::library::stock_of(state).as_ref()) {
        // Slice 42d: the two sizes compared, nothing about grip or collision
        // (those come from the checks after the vise is placed).
        let stock = |v: f64| format!("{} {}", crate::egui_app::stock_info::shown_len(v, u), u.suffix());
        let (n, o, tw) = (stock(w.across), mm(w.opens, u), stock(w.turned));
        let (words, status) = match fit {
            FitTurn::AsItStands => (format!("Fits as it stands: {n} between the jaws, opens {o}"), CheckStatus::Ok),
            FitTurn::Turned => (format!("Fits with the part turned 90°: {tw} between the jaws, opens {o}"), CheckStatus::Ok),
            FitTurn::Neither => (format!("Does not fit: {n} between the jaws ({tw} turned), opens {o}"), CheckStatus::Error),
        };
        check_status_line(ui, "workholding-verdict", &words, status);
        let shown = |v: f64| crate::egui_app::stock_info::shown_len(v, u);
        held = match fit {
            FitTurn::AsItStands => Some(top_view::Held { along: w.turned, across: w.across, turned: false, words: format!("{} × {}", shown(w.turned), shown(w.across)) }),
            FitTurn::Turned => Some(top_view::Held { along: w.across, across: w.turned, turned: true, words: format!("{} × {}", shown(w.across), shown(w.turned)) }),
            FitTurn::Neither => None,
        };
    }
    let list = state.workholding.list.clone().unwrap_or_default();
    ui.add_space(t.space_4);
    let wide = ui.available_width() > 2.0 * VIEW_W + t.space_16;
    ui.horizontal_top(|ui| {
        let w = if wide { ui.available_width() - VIEW_W - t.space_16 - 2.0 * ui.spacing().item_spacing.x } else { ui.available_width() };
        ui.vertical(|ui| {
            ui.set_width(w);
            if let Some(s) = super::system::of(&e) {
                super::system::figures(ui, s, &list, u);
                return;
            }
            sections(ui, &e, u);
            if let Some(fits) = &e.fits {
                super::system::fits_section(ui, fits, &list, u);
            }
            in_setup(ui, state, setup, &e);
        });
        if wide {
            ui.add_space(t.space_16);
            top_view::draw(ui, &e, VIEW_W, held.as_ref());
        }
    });
}

fn mm(v: f64, u: Unit) -> String {
    format!("{} {}", len(v, u, 3), u.suffix())
}

/// The entry's figures.
fn sections(ui: &mut Ui, e: &Entry, u: Unit) {
    match &e.what {
        What::Item(ItemKind::Vise(p)) => {
            section(ui, ("workholding-sheet", "Jaws"), "Jaws", true, |ui| {
                value_row(ui, "Jaw width", &mm(p.jaw_width, u));
                let from = match p.style {
                    ViseStyle::SelfCentering(sc) => sc.min_opening,
                    ViseStyle::Standard => 0.0,
                };
                value_row(ui, "Opens", &format!("{} to {}", len(from, u, 3), mm(p.max_opening, u)));
                value_row(ui, "Jaw height", &mm(p.jaw_height, u));
            });
            section(ui, ("workholding-sheet", "Body"), "Body", true, |ui| {
                value_row(ui, "Size", &format!("{} × {}", len(p.length, u, 3), mm(p.width, u)));
                value_row(ui, "Floor height", &mm(p.base_height, u));
            });
        }
        What::Item(ItemKind::Plate(p)) => {
            section(ui, ("workholding-sheet", "Plate"), "Plate", true, |ui| {
                value_row(ui, "Size", &format!("{} × {}", len(p.length, u, 3), mm(p.width, u)));
                value_row(ui, "Thickness", &mm(p.thickness, u));
                value_row(ui, "Grid", &format!("{} × {}", len(p.pitch_x, u, 3), mm(p.pitch_y, u)));
                value_row(ui, "Thread", &p.thread);
            });
        }
        What::Item(ItemKind::Setup(st)) => {
            section(ui, ("workholding-sheet", "Stack"), "Stack", true, |ui| {
                value_row(ui, "Vise", &format!("{}, opens {}", st.vise.base_name(), mm(st.vise.max_opening, u)));
                value_row(ui, "Parallels", if st.parallels.is_some() { "under the stock, fitted to it" } else { "none" });
                let seat = st.above_jaws.map_or_else(|| "on the vise floor".to_owned(), |a| format!("{} over the jaws", mm(a, u)));
                value_row(ui, "Stock top", &seat);
                value_row(ui, "Jaw opening", "follows the stock");
            });
        }
        // Slice 42j: `system::figures` draws it.
        What::Item(ItemKind::System(_)) => {}
        What::Item(ItemKind::Accessory(a)) => {
            section(ui, ("workholding-sheet", "Figures"), "Figures", true, |ui| {
                for (_, label, v) in a.dims() {
                    value_row(ui, label, &mm(v, u));
                }
                if let Some(h) = camcraft_app::accessory::shank::of(a) {
                    value_row(ui, "Key turns", h.turns_words());
                }
            });
        }
        What::Mesh { original, size } => {
            section(ui, ("workholding-sheet", "Shape"), "Shape", true, |ui| {
                value_row(ui, "Size", &format!("{} × {} × {}", len(size[0], u, 3), len(size[1], u, 3), mm(size[2], u)));
                value_row(ui, "Facets", &original.facets.len().to_string());
            });
        }
    }
}

/// "In this setup": how many items of the setup came from this entry.
fn in_setup(ui: &mut Ui, state: &State, setup: &str, e: &Entry) {
    let declared = (!setup.is_empty()).then_some(setup);
    let key = e.key();
    let w = &state.world;
    let n = camcraft_app::fixture::tagged(w, declared)
        .iter()
        .filter(|(name, ent)| super::rows::fixture_key(name, camcraft_app::fixture::def_of(w, ent).as_ref()) == key)
        .count();
    section(ui, ("workholding-sheet", "In this setup"), "In this setup", true, |ui| {
        let words = if n == 0 { "Not in the setup yet".to_owned() } else { format!("{n} in the setup") };
        text(ui, &words, Text::Note("workholding-in-setup"));
    });
}
