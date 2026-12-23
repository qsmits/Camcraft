//! The rows of the wire Setup home that act (flow slice 51c, flow v2 3.3):
//! the Start holes row with its Pick button. The row counts the start holes
//! of the setup (`SetStartHoles`) merged with the operations' own Start
//! picks, with the diameters of the holes they sit in; Pick arms the view
//! (`start_hole_pick`), Esc or the button ends it.
//!
//! Provenance: our own page design over this repo's commands; no vendor
//! material.

use egui::{Key, Modifiers, Ui};

use crate::start_hole_pick;
use crate::state::State;

use super::super::fields;
use super::super::layout::{self, grammar};
use super::wire::START_HOLES;

/// The Start holes row: the count and the diameters, and Pick at the
/// row's right; while it picks, Esc ends it and one hint line says what a
/// click takes (G4).
pub(super) fn start_holes_row(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let u = state.units();
    let holes = super::wire::hole_points(state, ctx);
    let words = super::wire::holes_words(holes.len(), &super::wire::diameters(ui, state, ctx, &holes), u);
    let picking = state.stock_ui.hole_pick;
    let clicked = grammar::plain_row(ui, START_HOLES, |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (text, name) = if picking { (start_hole_pick::STOP, "Stop picking start holes") } else { (start_hole_pick::PICK, "Pick start holes") };
            let clicked = fields::named(layout::button(ui, text), name).clicked();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(words.as_str()).truncate()));
            clicked
        })
        .inner
    });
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
