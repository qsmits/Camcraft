//! Selection actions above the geometry rows, from the interface plate walk.
use super::{GeoPick, SrcRef, State, Ui, command_key, drop_picks, pick_list, small_button, unpicked_source};
use crate::geo_pick_toggle;

pub(super) fn selection_actions(ui: &mut Ui, state: &mut State, target: &str) {
    let count = if state.op_ui.src_kind == 2 { state.op_ui.geo.len() } else { 0 };
    if state.edge_job.is_some() {
        ui.ctx().request_repaint();
        let cancel = small_button(ui, "Cancel edge selection").clicked();
        geo_pick_toggle::poll(state, cancel);
        return;
    }
    if state.geo_pick == GeoPick::Model && count == 0 {
        return;
    }
    let outline = geo_pick_toggle::outline_button(state);
    ui.horizontal(|ui| {
        if outline {
            if small_button(ui, "Select all").on_hover_text("Take closed outlines at the cut level").clicked() {
                geo_pick_toggle::select_outlines(state, false);
            }
        } else if state.geo_pick != GeoPick::Model {
            let item = match state.geo_pick {
                GeoPick::Face => "face",
                GeoPick::Edge => "edge",
                GeoPick::Vertex => "vertex",
                GeoPick::Model => "item",
            };
            let tip = format!("select every visible {item} - {}+click one to remove it", command_key());
            if small_button(ui, "Select all").on_hover_text(tip).clicked() {
                geo_pick_toggle::select_all(state);
            }
        }
        let after = match unpicked_source(state.op_ui.params.kind()) {
            SrcRef::Stock => "drop every pick - the stock bounds the operation again",
            _ => "drop every pick - the operation then waits for new ones",
        };
        if pick_list::clear(ui, count, after) {
            drop_picks(state, target);
        }
        if outline && small_button(ui, "All edges").on_hover_text("Take usable outline edges at all levels").clicked() {
            geo_pick_toggle::select_outlines(state, true);
        }
    });
}
