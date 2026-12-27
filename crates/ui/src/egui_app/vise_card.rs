//! The rows of a built-in vise: "Jaw opening", which lands when its field is left
//! (one `SetVise`), "Open to stock" while the stock asks for another opening,
//! how the part is turned with the way to its row, and "Above the jaws". A height
//! typed there raises the stock on parallels, or changes the pair that is there
//! (one `RaiseInVise`).
//!
//! The page keeps no draft: a field shows the document, and a number that it gave
//! goes to the queue in the same frame, or at the release of a drag
//! (`HoldingUi::edit`). What stands true of the hold is what the seat check finds, read
//! once for each change of the document (`vise_facts`).
//! Provenance: our own rows over this repo's vise and parallels fit; holding a part
//! in a vise on parallels is public shop practice.

use egui::{Rect, Ui};

use camcraft_app::accessory::Accessory;
use camcraft_app::seat_check::facts::On;
use camcraft_app::units;
use camcraft_app::vise::ViseParams;

use super::fields::num_row;
use super::layout::{button, note, prop_row};
use super::vise_facts;
use crate::state::{CommandKind, HoldingCmd, HoldingEdit, HoldingField, State};

/// The rows' labels.
pub(crate) const JAW_OPENING: &str = "Jaw opening";
pub(crate) const PART_TURNED: &str = "Part turned";
pub(crate) const ABOVE: &str = "Above the jaws";
/// How much of the height of the stock the jaws hold: a small number is normal.
pub(crate) const GRIP: &str = "Grip depth";
/// The button that opens or closes the jaws to the stock.
pub(crate) const CLOSE: &str = "Open to stock";

/// The rows of vise `name` (figures `p`) in `setup`, and under them what the last
/// step did to it.
pub(super) fn rows(ui: &mut Ui, state: &mut State, name: &str, p: &ViseParams, setup: Option<&str>) {
    numbers(ui, state, name, p, setup);
    if let Some(said) = state.holding_said(name) {
        note(ui, format!("Last step: {said}."));
    }
}

fn numbers(ui: &mut Ui, state: &mut State, name: &str, p: &ViseParams, setup: Option<&str>) {
    let u = state.units();
    let len = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
    let fact = vise_facts::of(state, name, setup);
    field(ui, state, name, setup, JAW_OPENING, HoldingField::Opening, p.opening);
    // The good words: only where the seat check has nothing against this vise.
    let seat = fact.as_ref().and_then(|f| f.sound());
    if let Some(wide) = fact.as_ref().and_then(|f| f.wide).filter(|w| (w - p.opening).abs() > vise_facts::SAME) {
        note(ui, format!("The stock is {} wide between the jaws.", len(wide)));
        // "Put the part in the vise" closes the jaws too: one way out at a time.
        if !super::fixture_says::held(state, name) && button(ui, CLOSE).on_hover_text("Move the jaws against the stock, as the vise stands").clicked() {
            state.pending.push_back(CommandKind::SetVise { name: name.to_owned(), params: p.clone(), from_stock: true });
        }
    } else if seat.is_some() {
        note(ui, "Closed on the stock.");
    }
    if let Some(s) = setup.map(str::to_owned).or_else(|| camcraft_app::setup::active(&state.world)) {
        let words = super::setup_home::part_turn::words(state, &s);
        let go = prop_row(ui, PART_TURNED, |ui| {
            ui.horizontal(|ui| {
                ui.label(words);
                button(ui, "Stock").on_hover_text("Open the Stock group, where the part is turned").clicked()
            })
            .inner
        });
        if go {
            // The row that is marked in the Browser is the one that Delete acts on.
            super::browser_pane::open_stock(state, &s);
        }
    }
    if let Some(seat) = seat {
        prop_row(ui, GRIP, |ui| ui.label(len(seat.grip)));
    }
    let Some(above) = fact.as_ref().and_then(|f| f.above) else { return };
    if p.seat_height() > 0.0 {
        // The stock lies on the step of the jaws: no pair goes under it.
        prop_row(ui, ABOVE, |ui| ui.label(len(above)));
    } else {
        field(ui, state, name, setup, ABOVE, HoldingField::Above, above);
        table_note(ui, state, name, p, setup, above);
    }
    let Some(seat) = seat else { return };
    let words = match &seat.on {
        On::Floor => "On the vise floor. A height typed here raises the stock on parallels.".to_owned(),
        On::Step => "On the step of the jaws.".to_owned(),
        On::Steel { names, height } if one_pair(state, names) => format!("On parallels of {}.", len(*height)),
        On::Steel { names, height } => format!("On {} of {}.", names.join(", "), len(*height)),
        On::Hangs => "Nothing under the stock: it hangs in the jaws by your word.".to_owned(),
    };
    note(ui, words);
}

/// At the height field: the vise ends below the machine table, or a height that is typed
/// here takes it there. The words are those of the parallels dialog, which does the same.
fn table_note(ui: &mut Ui, state: &State, name: &str, p: &ViseParams, setup: Option<&str>, above: f64) {
    let Some(table) = camcraft_app::fixture::table_box(&state.world, setup) else { return };
    let Some(e) = camcraft_app::model::find_by_name(&state.world, name) else { return };
    let Some(b) = camcraft_app::model::entity_world_aabb(&state.world, &e) else { return };
    let room = b.min.z - table.max.z;
    let mine = |h: &&HoldingEdit| h.vise == name && h.field == HoldingField::Above;
    let asked = state.holding.edit.as_ref().filter(mine).map_or(0.0, |h| h.value - above);
    let below = camcraft_app::fixture::below_the_table(&state.world, setup).into_iter().find(|(n, _)| n == name);
    let u = state.units();
    if let Some((_, by)) = below {
        note(ui, format!("The vise ends below the table by {} {}.", units::len(by, u, 3), u.suffix()));
    }
    // Any height that lifts the stock more than there is room under the vise.
    if room < p.jaw_height || asked > room {
        note(ui, super::fixture_accessory_dialog::FIT_SINKS_HINT);
    }
}

/// Is a pair of parallels all that carries the stock?
fn one_pair(state: &State, names: &[String]) -> bool {
    let def = |n: &String| camcraft_app::model::find_by_name(&state.world, n).and_then(|e| camcraft_app::fixture::def_of(&state.world, &e));
    matches!(names, [one] if matches!(def(one).and_then(|d| d.accessory), Some(Accessory::Parallels { .. })))
}

/// One number of the vise: it shows the document, or the number of a drag.
fn field(ui: &mut Ui, state: &mut State, vise: &str, setup: Option<&str>, label: &str, what: HoldingField, live: f64) {
    let mine = |e: &&HoldingEdit| e.vise == vise && e.field == what;
    let shown = state.holding.edit.as_ref().filter(mine).map_or(live, |e| e.value);
    let mut v = shown;
    let u = state.units();
    prop_row(ui, label, |ui| num_row(ui, u, &mut v));
    // The field writes its value only when the user edited it.
    if v.to_bits() != shown.to_bits() {
        state.holding.edit = Some(HoldingEdit { vise: vise.to_owned(), setup: setup.map(str::to_owned), field: what, value: v });
    }
}

/// Queue the number that the page gave, once no pointer is pressed on the page: a
/// drag is one undo step. Runs on each frame, also when another page opens.
pub(super) fn settle(ui: &Ui, state: &mut State, page: Rect) {
    let held = ui.input(|i| i.pointer.any_down() && i.pointer.press_origin().is_some_and(|p| page.contains(p)));
    if held {
        return;
    }
    let Some(e) = state.holding.edit.take() else { return };
    let command = match e.field {
        HoldingField::Above => CommandKind::Holding(HoldingCmd::Raise { setup: e.setup, vise: e.vise, above: e.value }),
        HoldingField::Opening => {
            let of = |s: &State| camcraft_app::model::find_by_name(&s.world, &e.vise).and_then(|v| camcraft_app::fixture::def_of(&s.world, &v))?.vise;
            let Some(p) = of(state) else { return };
            CommandKind::SetVise { name: e.vise.clone(), params: p.with_opening(e.value), from_stock: false }
        }
    };
    // Before what the frame queued: a switch of the setup or the document runs after.
    state.pending.push_front(command);
}

#[cfg(test)]
#[path = "vise_card_tests.rs"]
mod tests;
