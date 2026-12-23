//! The one-line summaries of the Wire Contour's folded groups (flow slice
//! 52, frame 24): the wire, what is cut, the passes, the tabs, the lead,
//! the taper and where the offset is applied, from the page's draft.
//!
//! Provenance: our own code; no vendor material.

use camcraft_app::links::Compensation;
use camcraft_app::model;
use camcraft_app::operation::{OpParams, WireContourOp, WireSide};
use camcraft_app::units;

use crate::state::State;

use super::DOT;

fn wire(state: &State) -> Option<&WireContourOp> {
    match &state.op_ui.params {
        OpParams::WireContour(w) => Some(w),
        _ => None,
    }
}

/// The wire: its name, diameter and material ("EDM-W025 · Ø 0.250 brass").
pub(in super::super) fn tool(state: &State) -> String {
    let name = &state.op_ui.tool;
    if name.is_empty() {
        return "no wire".to_owned();
    }
    let Some(t) = model::find_by_name(&state.world, name).and_then(|e| model::tool_of(&state.world, &e)) else {
        return name.clone();
    };
    let u = state.units();
    let mut s = format!("{name}{DOT}\u{d8} {}", units::len(t.diameter, u, 3));
    if !t.material_group.is_empty() {
        s.push(' ');
        s.push_str(&t.material_group);
    }
    s
}

/// The side's word in a summary.
pub(super) const fn side_word(side: WireSide) -> &'static str {
    match side {
        WireSide::Die => "die",
        WireSide::Punch => "punch",
        WireSide::Left => "open run, kerf left",
        WireSide::Right => "open run, kerf right",
        WireSide::Centre => "slit",
    }
}

/// What is cut, the side and the start hole ("1 pick · die · start hole set").
pub(in super::super) fn geometry(state: &State) -> String {
    let Some(w) = wire(state) else { return String::new() };
    let picks = super::source_text(state, "no profile");
    let start = if !w.picks.start.is_empty() {
        "start hole set"
    } else if w.side.is_open_side() {
        "threaded outside"
    } else {
        "no start hole"
    };
    format!("{picks}{DOT}{}{DOT}{start}", side_word(w.side))
}

/// The count of cuts and the last offset of the pass plan (slice 52b).
pub(in super::super) fn passes(state: &State) -> String {
    use super::super::super::wire_page::plan;
    let Some(w) = wire(state) else { return String::new() };
    let setup = model::find_by_name(&state.world, &state.op_ui.name).and_then(|e| model::operation_of(&state.world, &e)).and_then(|o| o.setup);
    let conds = plan::conditions(&state.world, setup.as_deref());
    let wire = model::find_by_name(&state.world, &state.op_ui.tool).and_then(|e| model::tool_of(&state.world, &e)).map(|t| t.diameter);
    let rows = plan::cuts(w);
    let count = if rows.len() == 1 { "1 cut".to_owned() } else { format!("{} cuts", rows.len()) };
    let last = rows.last().map_or("", |c| plan::condition(w, *c));
    match plan::kerf(&conds, wire, last) {
        Some((r, g)) => format!("{count}{DOT}last offset {}", units::len(r + g, state.units(), 3)),
        None if w.condition.is_empty() => format!("{count}{DOT}no condition"),
        None => format!("{count}{DOT}{}", w.condition),
    }
}

/// The tabs: their count and width, and when they are cut off.
pub(in super::super) fn tabs(state: &State) -> String {
    let Some(w) = wire(state) else { return String::new() };
    let Some(t) = &w.tabs else {
        return if w.capture { "No tabs \u{b7} piece captured".to_owned() } else { "No tabs".to_owned() };
    };
    let u = state.units();
    let count = t.count.map_or_else(|| "? tabs".to_owned(), |n| n.to_string());
    let width = t.width.map_or_else(|| "?".to_owned(), |v| units::len(v, u, 3));
    format!("{count} \u{d7} {width}{DOT}cut off after the main cut")
}

/// The lead and the closing overlap.
pub(in super::super) fn leads(state: &State) -> String {
    let Some(w) = wire(state) else { return String::new() };
    let u = state.units();
    let mut s = match w.lead_arc_radius {
        Some(r) => format!("Arc {}", units::len(r, u, 3)),
        None => "Straight".to_owned(),
    };
    if w.overlap != 0.0 {
        s.push_str(DOT);
        s.push_str(&format!("overlap {}", units::len(w.overlap, u, 3)));
    }
    s
}

/// Vertical, or the taper angle; the 4-axis cut.
pub(in super::super) fn taper(state: &State) -> String {
    let Some(w) = wire(state) else { return String::new() };
    let mut s = if w.taper_deg == 0.0 { "Vertical".to_owned() } else { format!("{:.3}\u{b0}", w.taper_deg) };
    if w.four_axis.is_some() {
        s.push_str(DOT);
        s.push_str("4-axis");
    }
    s
}

/// Where the wire's offset is applied, and the sharp inside corners.
pub(in super::super) fn accuracy(state: &State) -> String {
    let Some(w) = wire(state) else { return String::new() };
    let mut s = match w.compensation {
        Compensation::Computer => "Offset in the computer",
        Compensation::Control => "Offset in the control",
        Compensation::Wear => "Wear in the control",
    }
    .to_owned();
    if w.sharp_corners {
        s.push_str(DOT);
        s.push_str("sharp corners");
    }
    s
}
