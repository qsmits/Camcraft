//! The rows of the groups that the table of the operation page names. A body
//! draws and queues; it holds no state of its own.
//!
//! Provenance: our own code; no vendor material.

use egui::Ui;

use crate::state::State;

use super::super::layout::{consequence_wide, prop_grid};
use super::super::op_tabs::has_section;
use super::super::params_page::params_fields;
use super::super::{boundary, engrave_text, feeds_page, geo_page, offset_pick_rows, sinker_pick_rows, start_exit_rows, turning_start_exit_rows};
use super::header;
use super::table::{GroupId, Rows};

pub(super) fn tool(ui: &mut Ui, state: &mut State, rows: &Rows<'_>) {
    // The card grammar, first on the Drill (owner 22 Dec): Tool and Cutting data.
    if state.op_ui.params.kind() == camcraft_app::operation::OpType::Drill {
        return super::drill_card::tool(ui, state, rows);
    }
    // Every other kind with a library tool (not a wire EDM): the same card.
    let info = state.op_ui.params.kind().info();
    if info.mounts_tool() && info.family() != camcraft_app::operation::Family::WireEdm {
        return super::drill_card::tool_any(ui, state, rows);
    }
    prop_grid(ui, "op_header_tool", |ui| header::tool_rows(ui, state, rows.live, rows.live.is_some()));
    params_fields(ui, state, GroupId::Tool.section());
    // M13.2: material, edge, flutes and the suggestion.
    feeds_page::cutting_group(ui, state, rows.target);
}

pub(super) fn geometry(ui: &mut Ui, state: &mut State, rows: &Rows<'_>) {
    // In a grammar card the rows are its kit rows (a grid cell would narrow
    // the drop-downs to the grid's column).
    if super::super::layout::grammar::label_column().is_some() {
        header::link_rows(ui, state, rows.target, rows.live);
    } else {
        prop_grid(ui, "op_header_link", |ui| header::link_rows(ui, state, rows.target, rows.live));
    }
    engrave_text::text_group(ui, state, rows.target, rows.live);
    // The walk of 22 Dec: a hole kind machines its hole list, so the Holes
    // rows come first, and the model-pick rows (what a click selects, the
    // stock contour) show only while picks are stored, to remove them.
    let holes = crate::hole_pick::takes(&state.op_ui.params);
    if holes {
        params_fields(ui, state, GroupId::Geometry.section());
    }
    if !holes || state.op_ui.src_kind == 2 {
        crate::frame_cost::time("ui/properties.op.picks", || geo_page::pick_rows(ui, state, rows.target, rows.setup, rows.pal));
    }
    if let Some(note) = rows.live.and_then(|op| crate::height_memo::pocket_fit::advice(&state.world, rows.target, op)) {
        consequence_wide(ui, &note);
    }
    if !holes {
        params_fields(ui, state, GroupId::Geometry.section());
    }
    // The Boundary group (M11.5): how far the area reaches.
    crate::frame_cost::time("ui/properties.op.boundary", || boundary::boundary_group(ui, state));
    if !has_section(state.op_ui.params.kind(), GroupId::Leads.section()) {
        pick_groups(ui, state);
    }
}

pub(super) fn heights(ui: &mut Ui, state: &mut State, _: &Rows<'_>) {
    params_fields(ui, state, GroupId::Heights.section());
}

pub(super) fn passes(ui: &mut Ui, state: &mut State, _: &Rows<'_>) {
    params_fields(ui, state, GroupId::Passes.section());
}

pub(super) fn leads(ui: &mut Ui, state: &mut State, _: &Rows<'_>) {
    params_fields(ui, state, GroupId::Leads.section());
    pick_groups(ui, state);
}

/// The start, exit and order rows of every kind (#3324 to #3333, O12): on
/// the Entry and exit group, or on Geometry for a kind without that group
/// (Face, Drill). The tab page draws them on the same tab.
pub(super) fn pick_groups(ui: &mut Ui, state: &mut State) {
    let kind = state.op_ui.params.kind();
    let u = state.units();
    sinker_pick_rows::sinker_pick_groups(ui, u, &mut state.op_ui.params);
    start_exit_rows::hole_order_groups(ui, u, &mut state.op_ui.params);
    start_exit_rows::closed_loop_groups(ui, u, &mut state.op_ui.params);
    offset_pick_rows::offset_groups(ui, u, &mut state.op_ui.params);
    offset_pick_rows::circular_groups(ui, u, &mut state.op_ui.params);
    start_exit_rows::not_taken_groups(ui, kind);
    turning_start_exit_rows::meridian_groups(ui, u, &mut state.op_ui.params);
}

pub(super) fn accuracy(ui: &mut Ui, state: &mut State, _: &Rows<'_>) {
    params_fields(ui, state, GroupId::Accuracy.section());
}

/// The wire family's groups (flow slice 52). Tool: the wire alone.
pub(super) fn wire_tool(ui: &mut Ui, state: &mut State, rows: &Rows<'_>) {
    super::drill_card::tool_wire(ui, state, rows);
    // Flow slice 52f: a wire that the Agie qualities are not measured for.
    let tool = state.op_ui.tool.clone();
    super::super::layout::grammar::form(ui, |ui| super::super::agie_ask::wire_note(ui, state, rows.setup, &tool));
}

/// The wire's Passes: the Agie quality or the missing condition first (flow
/// slice 52f), then the pass plan.
pub(super) fn wire_passes(ui: &mut Ui, state: &mut State, rows: &Rows<'_>) {
    super::super::layout::grammar::form(ui, |ui| super::super::agie_ask::draw_for_draft(ui, state, rows.setup));
    params_fields(ui, state, GroupId::Passes.section());
}

/// The wire's Geometry: the source, its picks, the side and the start hole.
/// No Boundary group: a wire cuts its profile, never an area.
pub(super) fn wire_geometry(ui: &mut Ui, state: &mut State, rows: &Rows<'_>) {
    header::link_rows(ui, state, rows.target, rows.live);
    crate::frame_cost::time("ui/properties.op.picks", || geo_page::pick_rows(ui, state, rows.target, rows.setup, rows.pal));
    params_fields(ui, state, GroupId::Geometry.section());
}

pub(super) fn tabs(ui: &mut Ui, state: &mut State, _: &Rows<'_>) {
    params_fields(ui, state, GroupId::Tabs.section());
}

pub(super) fn taper(ui: &mut Ui, state: &mut State, _: &Rows<'_>) {
    params_fields(ui, state, GroupId::Taper.section());
}
