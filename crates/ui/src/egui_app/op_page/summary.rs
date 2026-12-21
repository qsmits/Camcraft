//! The one-line summaries of the plan-B page's folded groups (#5502),
//! from the draft (`state.op_ui`): what a folded group would show if it
//! were open, in a few words. Pure; the tests read it.
//!
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::units;

use crate::state::State;

use super::super::heights_row::Reading;

const DOT: &str = " \u{b7} ";

/// The tool, the feed and the coolant.
pub(super) fn contour_tool(state: &State) -> String {
    let OpParams::Contour { feed, .. } = &state.op_ui.params else { return String::new() };
    let u = state.units();
    let tool = if state.op_ui.tool.is_empty() { "no tool" } else { state.op_ui.tool.as_str() };
    let mut s = format!("{tool}{DOT}F {}", units::feed(*feed, u));
    let coolant = model::find_by_name(&state.world, &state.op_ui.name)
        .and_then(|e| model::operation_of(&state.world, &e))
        .map(|o| o.coolant.label());
    if let Some(c) = coolant {
        s.push_str(DOT);
        s.push_str(c);
    }
    s
}

/// The picks, the side and the direction.
pub(super) fn contour_geometry(state: &State) -> String {
    let OpParams::Contour { side, climb, .. } = &state.op_ui.params else { return String::new() };
    // #7528: the source reads as the Geometry body does
    // (geo_page.rs), so a default source is not "no picks".
    let ui = &state.op_ui;
    let picks = if ui.src_kind == 1 && !ui.src_name.is_empty() {
        format!("whole of '{}'", ui.src_name)
    } else if ui.src_kind != 2 {
        "whole stock contour (default)".to_owned()
    } else {
        match ui.geo.len() {
            0 => "no picks".to_owned(),
            1 => "1 pick".to_owned(),
            n => format!("{n} picks"),
        }
    };
    let side = match side {
        Side::Auto => "Auto",
        Side::Inside => "Inside",
        Side::Outside => "Outside",
    };
    let dir = if *climb { "Climb" } else { "Conventional" };
    format!("{picks}{DOT}{side}{DOT}{dir}")
}

/// The heights, as a program Z.
pub(super) fn contour_heights(state: &State) -> String {
    let OpParams::Contour { clearance_z, top_z, bottom_z, tilt, .. } = &state.op_ui.params else { return String::new() };
    let setup = model::find_by_name(&state.world, &state.op_ui.name)
        .and_then(|e| model::operation_of(&state.world, &e))
        .and_then(|o| o.setup);
    let src = state.op_ui.src();
    let (mut world_z, mut axis) = (false, false);
    let mut z = |h| {
        let (t, reading) = super::super::heights_row::summary_z(&state.world, setup.as_deref(), Some(&src), *tilt, h);
        world_z |= reading == Reading::World;
        axis |= reading == Reading::Axis;
        t
    };
    let (c, t, b) = (z(clearance_z), z(top_z), z(bottom_z));
    let tail = match (world_z, axis) {
        (true, _) => " (world Z)",
        (false, true) => " (tool axis)",
        (false, false) => "",
    };
    format!("Clearance {c}{DOT}Top {t}{DOT}Bottom {b}{tail}")
}

/// The stock that stays, the tabs and the finish.
pub(super) fn contour_passes(state: &State) -> String {
    let OpParams::Contour { stock_to_leave, tab_count, finish, .. } = &state.op_ui.params else { return String::new() };
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    let tabs = match tab_count {
        0 => "no tabs".to_owned(),
        1 => "1 tab".to_owned(),
        n => format!("{n} tabs"),
    };
    let fin = if finish.is_some() { format!("{DOT}finish") } else { String::new() };
    format!("leave {}{DOT}{tabs}{fin}", len(*stock_to_leave))
}

/// The lead and the entry.
pub(super) fn contour_leads(state: &State) -> String {
    let OpParams::Contour { lead, entry, .. } = &state.op_ui.params else { return String::new() };
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    let lead = match lead {
        Lead::None => "no lead".to_owned(),
        Lead::Linear { length } => format!("Linear {}", len(*length)),
        Lead::Perpendicular { length } => format!("Perpendicular {}", len(*length)),
        Lead::Arc { radius } => format!("Arc {}", len(*radius)),
        Lead::Tangential { radius } => format!("Tangential {}", len(*radius)),
    };
    format!("{lead}{DOT}{} entry", super::super::lead_page::entry_name(*entry))
}

/// The tolerance and the cutter compensation.
pub(super) fn contour_accuracy(state: &State) -> String {
    let OpParams::Contour { tolerance, links, .. } = &state.op_ui.params else { return String::new() };
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    format!("tol {}{DOT}{}", len(*tolerance), super::super::approach_page::compensation_name(links.approach.compensation))
}
