//! The rows of the wire Setup home that act (flow slice 51c, flow v2 3.3):
//! Pick under the Start holes row (the row itself is slice 50's
//! `start_hole_row`); Pick arms the view (`start_hole_pick`), Esc or the
//! button ends it.
//!
//! Provenance: our own page design over this repo's commands; no vendor
//! material.

use egui::{Key, Modifiers, Ui};

use crate::start_hole_pick;
use crate::state::State;

use super::super::fields;
use super::super::layout::{self, grammar};

/// Pick at the right, under the Start holes row; while it picks, Esc ends
/// it and one hint line says what a click takes (G4).
pub(super) fn start_holes_row(ui: &mut Ui, state: &mut State, _ctx: Option<&str>) {
    let picking = state.stock_ui.hole_pick;
    // On its own line under the row of slice 50 (a row is one line high).
    let clicked = ui
        .with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            let (text, name) = if picking { (start_hole_pick::STOP, "Stop picking start holes") } else { (start_hole_pick::PICK, "Pick start holes") };
            fields::named(layout::button(ui, text), name).clicked()
        })
        .inner;
    if clicked {
        start_hole_pick::toggle(state);
    }
    if state.stock_ui.hole_pick && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        start_hole_pick::disarm(state);
        *state.status = "Stopped picking start holes".into();
    }
    if state.stock_ui.hole_pick {
        grammar::fact(ui, "Click a hole or a flat face \u{b7} Esc ends");
    }
}
