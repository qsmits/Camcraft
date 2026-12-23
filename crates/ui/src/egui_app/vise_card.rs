//! A built-in vise's rows in the card grammar (ui/card-layout/GRAMMAR.md,
//! R3, R7, G7): one field for one concept. "Jaw opening" is the opening,
//! proposed from the stock (the result line says so); a typed opening has
//! the value dot, and "Back to automatic" in the field's menu opens the
//! jaws to the stock again - the buttons "Set opening" and "Open to stock"
//! are gone. "Part turned" is read-only here, with the way to the Stock
//! group where it is chosen (owner test 10). "Above the jaws" is how far
//! the stock top stands over the jaws; typing a height raises the stock on
//! parallels to it (the old "Raise on parallels" button), one undo step.
//! Each edit is the command it was before: `SetVise`, `InsertAccessory`.
//! Provenance: our own rows over this repo's vise and parallels fit;
//! holding a part in a vise on parallels is public shop practice.

use egui::Ui;

use camcraft_app::units::{self, Unit};
use camcraft_app::vise::ViseParams;

use super::layout::{grammar, prop_row};
use crate::state::{CommandKind, State};

/// The rows' labels.
pub(crate) const JAW_OPENING: &str = "Jaw opening";
pub(crate) const PART_TURNED: &str = "Part turned";
pub(crate) const ABOVE: &str = "Above the jaws";
/// The field menu's item that gives a typed value back to the app.
pub(crate) const BACK: &str = "Back to automatic";

/// Is the field `r` being edited (typed in or dragged)? A value lands when
/// it is not: Enter (the pane's field ring moves the focus on), a click
/// elsewhere, the end of a drag.
fn editing(r: &egui::Response) -> bool {
    r.has_focus() || r.dragged()
}

/// The rows of vise `name` (params `p`) in `setup`.
pub(super) fn rows(ui: &mut Ui, state: &mut State, name: &str, p: &ViseParams, setup: Option<String>) {
    let u = state.units();
    jaw_opening(ui, state, name, p, u);
    if let Some(s) = setup.clone().or_else(|| camcraft_app::setup::active(&state.world)) {
        part_turned(ui, state, &s);
    }
    super::parallels::vise(ui, state, name, setup, u);
}

/// The opening that the stock asks for, as the vise stands.
fn automatic(state: &State, name: &str) -> Option<f64> {
    super::issues_card::seat_rows::opening_of(state, name)
}

fn jaw_opening(ui: &mut Ui, state: &mut State, name: &str, p: &ViseParams, u: Unit) {
    let auto = automatic(state, name);
    let typed = auto.is_some_and(|a| (a - p.opening).abs() > 1e-3);
    // Shown as the Stock page shows the stock (0.01 mm steps): float noise of
    // the stock box (53.7195) reads 53.720, and is no typed value.
    let shown = super::stock_info::snap_len(p.opening);
    let mut v = *state.vise_opening_draft(name, shown);
    let r = prop_row(ui, JAW_OPENING, |ui| super::fields::num_field(ui, u, &mut v));
    *state.vise_opening_draft(name, shown) = v;
    if typed {
        grammar::typed_dot(ui, r.rect, "typed - the field's menu has Back to automatic");
    }
    let items = [solidcraft_ui_kit::Item::action(BACK, BACK, "").on_if(typed)];
    let mut set = None;
    // Against the SHOWN value: its rounding (up to 0.005 mm) is nothing that
    // the user typed. One try for each typed value: a refused one is said once, not every frame.
    let tried = ui.make_persistent_id(("jaw-opening-tried", name));
    if solidcraft_ui_kit::Menu::context_items(&r, &items).is_some() {
        set = Some((p.clone(), true));
    } else if !editing(&r) && (v - shown).abs() > SAME && ui.data(|d| d.get_temp::<f64>(tried)) != Some(v) {
        ui.data_mut(|d| d.insert_temp(tried, v));
        set = Some((p.with_opening(v), false));
    }
    if let Some((params, from_stock)) = set {
        state.pending.push_back(CommandKind::SetVise { name: name.to_owned(), params, from_stock });
    }
    let (text, short) = match (typed, auto) {
        (false, Some(_)) => ("automatic · from the stock".to_owned(), "automatic"),
        (true, Some(a)) => (format!("typed · automatic {}", units::len(a, u, 3)), "typed"),
        (_, None) => ("no stock to open to".to_owned(), "no stock"),
    };
    grammar::result_as(ui, &text, short);
}

fn part_turned(ui: &mut Ui, state: &mut State, setup: &str) {
    let words = match camcraft_app::commands::vise_turn_place::part_turn(&state.world, setup) {
        Some(deg) => format!("{deg}°"),
        None => camcraft_app::setup_align::describe(camcraft_app::setup_align::stored(&state.world, setup)),
    };
    if grammar::value_link(ui, PART_TURNED, &words, "Stock") {
        super::browser_pane::open_stock(state, setup);
    }
}

/// Below this a field's value is the value that stands (mm): the field
/// shows three decimals, so its own rounding is no typed value.
const SAME: f64 = 1e-3;
