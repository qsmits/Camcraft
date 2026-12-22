//! The folded-group lines of the kinds on the operation page after the 2D
//! Adaptive (flow slices 17 and 18): the Tool, Geometry and Heights lines
//! read the fields that these kinds share; Passes and the rest are each
//! kind's own. Pure; the tests read it.
//!
//! Provenance: our own code; no vendor material involved.

use camcraft_app::cl::ThreadHand;
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::machining2d::BoreStrategy;
use camcraft_app::operation::{Height, OpParams, Tilt};
use camcraft_app::units;

use crate::state::State;

use super::{DOT, program_z, source_text, tool_line};

/// The feed of a draft of these kinds.
fn feed_of(p: &OpParams) -> Option<f64> {
    match p {
        OpParams::Finish3D { feed, .. }
        | OpParams::Slot { feed, .. }
        | OpParams::Circular { feed, .. }
        | OpParams::Bore { feed, .. }
        | OpParams::Thread { feed, .. } => Some(*feed),
        _ => None,
    }
}

/// The clearance, the top and the bottom of a draft of these kinds, its
/// tilted plane, and the word for its top (a hole's is the feed height).
type Heights<'a> = (&'a Height, &'a Height, Option<&'a Height>, Option<Tilt>, &'static str);

fn heights_of(p: &OpParams) -> Option<Heights<'_>> {
    match p {
        OpParams::Finish3D { clearance_z, top_z, bottom_z, .. } => Some((clearance_z, top_z, Some(bottom_z), None, "Top")),
        OpParams::Slot { clearance_z, top_z, bottom_z, tilt, .. } | OpParams::Circular { clearance_z, top_z, bottom_z, tilt, .. } => {
            Some((clearance_z, top_z, Some(bottom_z), *tilt, "Top"))
        }
        OpParams::Bore { clearance_z, top_z, bottom_z, .. } | OpParams::Thread { clearance_z, top_z, bottom_z, .. } => {
            Some((clearance_z, top_z, bottom_z.as_ref(), None, "Feed height"))
        }
        _ => None,
    }
}

/// The milling direction of a draft that has one.
fn climb_of(p: &OpParams) -> Option<bool> {
    match p {
        OpParams::Finish3D { climb, .. }
        | OpParams::Slot { climb, .. }
        | OpParams::Circular { climb, .. }
        | OpParams::Bore { climb, .. }
        | OpParams::Thread { climb, .. } => Some(*climb),
        _ => None,
    }
}

/// What a new operation of the kind cuts with no pick.
fn default_source(p: &OpParams) -> &'static str {
    match p {
        OpParams::Finish3D { .. } => "whole model (default)",
        OpParams::Slot { .. } => "typed ends A and B",
        OpParams::Circular { .. } => "typed circle",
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
    let src = match p {
        OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => match holes.len() {
            0 => "no holes".to_owned(),
            1 => "1 hole".to_owned(),
            n => format!("{n} holes"),
        },
        _ => source_text(state, default_source(p)),
    };
    match climb_of(p) {
        Some(true) => format!("{src}{DOT}Climb"),
        Some(false) => format!("{src}{DOT}Conventional"),
        None => src,
    }
}

/// The heights as program Z.
pub(in super::super) fn heights(state: &State) -> String {
    let Some((clearance, top, bottom, tilt, word)) = heights_of(&state.op_ui.params) else { return String::new() };
    match bottom {
        Some(b) => program_z(state, tilt, &[("Clearance", clearance), (word, top), ("Bottom", b)]),
        None => format!("{}{DOT}to each hole's floor", program_z(state, tilt, &[("Clearance", clearance), (word, top)])),
    }
}

/// The entry into material, and the start: automatic until picked.
pub(in super::super) fn leads(state: &State) -> String {
    let (entry, picked) = match &state.op_ui.params {
        OpParams::Slot { entry, picks, .. } | OpParams::Circular { entry, picks, .. } => (*entry, !picks.start.is_empty()),
        OpParams::Bore { entry, picks, .. } => (*entry, !picks.start.is_empty()),
        _ => return String::new(),
    };
    let start = if picked { "picked" } else { "automatic" };
    format!("{} entry{DOT}start {start}", super::super::super::lead_page::entry_name(entry))
}

/// The Slot's width, its stepover, the depth per pass and the stock it
/// leaves.
pub(in super::super) fn slot_passes(state: &State) -> String {
    let OpParams::Slot { width, stepover, stepdown, stock_to_leave, .. } = &state.op_ui.params else { return String::new() };
    let len = |v: f64| units::len(v, state.units(), 3);
    format!("width {}{DOT}stepover {}{DOT}depth {}{DOT}leave {}", len(*width), len(*stepover), len(*stepdown), len(*stock_to_leave))
}

/// The Circular's stepover, the depth per pass, the stock it leaves, and
/// the vault.
pub(in super::super) fn circular_passes(state: &State) -> String {
    let OpParams::Circular { stepover, stepdown, stock_to_leave, vault, .. } = &state.op_ui.params else { return String::new() };
    let len = |v: f64| units::len(v, state.units(), 3);
    let vault = if *vault { format!("{DOT}dome floor") } else { String::new() };
    format!("stepover {}{DOT}depth {}{DOT}leave {}{vault}", len(*stepover), len(*stepdown), len(*stock_to_leave))
}

/// The Bore's strategy, the stock it leaves and its tolerance.
pub(in super::super) fn bore_passes(state: &State) -> String {
    let OpParams::Bore { strategy, stock_to_leave, tolerance, .. } = &state.op_ui.params else { return String::new() };
    let len = |v: f64| units::len(v, state.units(), 3);
    let name = match strategy {
        BoreStrategy::Rings => "Rings",
        BoreStrategy::Helical { spring_pass: false } => "Helical",
        BoreStrategy::Helical { spring_pass: true } => "Helical, spring pass",
    };
    format!("{name}{DOT}leave {}{DOT}tol {}", len(*stock_to_leave), len(*tolerance))
}

/// The Thread's pitch, its hand and the infeed per pass.
pub(in super::super) fn thread_passes(state: &State) -> String {
    let OpParams::Thread { pitch, hand, infeed, external, .. } = &state.op_ui.params else { return String::new() };
    let len = |v: f64| units::len(v, state.units(), 3);
    let pitch = pitch.map_or_else(|| "pitch from the tool".to_owned(), |p| format!("pitch {}", len(p)));
    let hand = if matches!(hand, ThreadHand::Left) { "left hand" } else { "right hand" };
    let side = if *external { "external" } else { "internal" };
    format!("{side}{DOT}{pitch}{DOT}{hand}{DOT}infeed {}", len(*infeed))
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
