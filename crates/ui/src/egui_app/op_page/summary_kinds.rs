//! The folded-group lines of the kinds on the operation page after the 2D
//! Adaptive (flow slices 17 and 18): the Tool, Geometry and Heights lines
//! read the fields that these kinds share; Passes and the rest are each
//! kind's own. Pure; the tests read it.
//!
//! Provenance: our own code; no vendor material involved.

use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::operation::{Height, OpParams, Tilt};
use camcraft_app::units;

use crate::state::State;

use super::{DOT, program_z, source_text, tool_line};

/// The feed of a draft of these kinds.
fn feed_of(p: &OpParams) -> Option<f64> {
    match p {
        OpParams::Finish3D { feed, .. } => Some(*feed),
        _ => None,
    }
}

/// The clearance, the top and the bottom of a draft of these kinds, and its
/// tilted plane.
fn heights_of(p: &OpParams) -> Option<(&Height, &Height, Option<&Height>, Option<Tilt>)> {
    match p {
        OpParams::Finish3D { clearance_z, top_z, bottom_z, .. } => Some((clearance_z, top_z, Some(bottom_z), None)),
        _ => None,
    }
}

/// The milling direction of a draft that has one.
fn climb_of(p: &OpParams) -> Option<bool> {
    match p {
        OpParams::Finish3D { climb, .. } => Some(*climb),
        _ => None,
    }
}

/// What a new operation of the kind cuts with no pick.
fn default_source(p: &OpParams) -> &'static str {
    match p {
        OpParams::Finish3D { .. } => "whole model (default)",
        _ => "no picks",
    }
}

/// The tool, the feed and the coolant.
pub(in super::super) fn tool(state: &State) -> String {
    feed_of(&state.op_ui.params).map_or_else(String::new, |f| tool_line(state, f))
}

/// What the operation cuts, and its direction where it has one.
pub(in super::super) fn geometry(state: &State) -> String {
    let p = &state.op_ui.params;
    let src = source_text(state, default_source(p));
    match climb_of(p) {
        Some(true) => format!("{src}{DOT}Climb"),
        Some(false) => format!("{src}{DOT}Conventional"),
        None => src,
    }
}

/// The heights as program Z.
pub(in super::super) fn heights(state: &State) -> String {
    let Some((clearance, top, bottom, tilt)) = heights_of(&state.op_ui.params) else { return String::new() };
    match bottom {
        Some(b) => program_z(state, tilt, &[("Clearance", clearance), ("Top", top), ("Bottom", b)]),
        None => format!("{}{DOT}to each hole's floor", program_z(state, tilt, &[("Clearance", clearance), ("Top", top)])),
    }
}

/// The 3D Finish's pattern, its cusp height and its stepover.
pub(in super::super) fn finish3d_passes(state: &State) -> String {
    let OpParams::Finish3D { pattern, tolerance, stepover, .. } = &state.op_ui.params else { return String::new() };
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    let name = super::super::super::mill3d_page::pattern_row::name(*pattern);
    let step = match (pattern, stepover) {
        (FinishPattern::Waterline, _) => "levels from the cusp".to_owned(),
        (_, Some(s)) => format!("stepover {}", len(*s)),
        (_, None) => "stepover automatic".to_owned(),
    };
    format!("{name}{DOT}cusp {}{DOT}{step}", len(*tolerance))
}

/// The 3D Finish's chord tolerance.
pub(in super::super) fn finish3d_accuracy(state: &State) -> String {
    let OpParams::Finish3D { chord_tolerance, .. } = &state.op_ui.params else { return String::new() };
    let u = state.units();
    match chord_tolerance {
        Some(t) => format!("tolerance {}", units::len(*t, u, 4)),
        None => "tolerance automatic".to_owned(),
    }
}
