//! The Select all row of the Geometry group (#6099): the closed outlines of
//! a 2D Contour, with a way to stop, else each visible item of the pick mode.
//!
//! Provenance: our own port of the row in `geo_page`.

use super::{GeoPick, State, Ui, command_key, small_button};
use crate::geo_pick_toggle;

pub(super) fn select_row(ui: &mut Ui, state: &mut State) {
    if geo_pick_toggle::selecting(state) {
        ui.ctx().request_repaint();
        let stop = small_button(ui, "Stop selecting").clicked();
        geo_pick_toggle::poll(state, stop);
        return;
    }
    if geo_pick_toggle::outline_button(state) {
        ui.horizontal(|ui| {
            if small_button(ui, "Select all").on_hover_text("Take the closed outlines at the cut level").clicked() {
                geo_pick_toggle::select_outlines(state, false);
            }
            if small_button(ui, "All edges").on_hover_text("Take the edges of the closed outlines at all levels").clicked() {
                geo_pick_toggle::select_outlines(state, true);
            }
        });
        return;
    }
    if state.geo_pick != GeoPick::Model
        && small_button(ui, "Select all")
            .on_hover_text(format!(
                "select every visible {} - {}+click one to remove it",
                match state.geo_pick {
                    GeoPick::Face => "face",
                    GeoPick::Edge => "edge",
                    GeoPick::Vertex => "vertex",
                    GeoPick::Model => "item",
                },
                command_key()
            ))
            .clicked()
    {
        crate::geo_pick_toggle::select_all(state);
    }
}
