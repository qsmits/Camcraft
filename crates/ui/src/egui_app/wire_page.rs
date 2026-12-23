//! The operation page: the Wire Contour's fields (#532), by the groups of
//! the wire set (flow slice 52, frame 24 of flow v2): the side and the
//! start hole on Geometry; the lead, the closing overlap, the run-out
//! clearance and the exit on "Entry and exit"; the offset mode (#4243),
//! the sharp inside corners and the 4-axis verify tolerance (#1170) on
//! Accuracy. The passes, the tabs and the taper have their own files.
//! Every value edits the page draft; Apply rides the command history
//! (EditOperationParams, undoable), whose door refuses a condition the
//! machine does not state. No feed: a wire cut states none - the control's
//! generator sets it.
//!
//! Provenance: our own UI over our own wire parameters (general wire
//! EDM practice, cited in `motion::wire_edm`); no vendor text.

use super::fields::*;
use camcraft_app::links::Compensation;
use camcraft_app::operation::{WireContourOp, WireSide};

use super::op_tabs::{SEC_TABS, SEC_TAPER, adv};

#[cfg(test)]
#[path = "wire_page_tests.rs"]
pub(super) mod tests;
#[cfg(test)]
#[path = "wire_page_plan_tests.rs"]
mod plan_tests;
#[cfg(test)]
#[path = "wire_page_rule_tests.rs"]
mod rule_tests;

// The groups with many rows (the 400-line law).
#[path = "wire_page_passes.rs"]
mod passes;
#[path = "wire_page_plan.rs"]
pub(super) mod plan;
#[path = "wire_page_tabs.rs"]
mod tabs;
#[path = "wire_page_taper.rs"]
mod taper;
#[path = "wire_page_start.rs"]
mod start;

/// The side's short word in the list, and what it means as the grey line
/// under it (flow slice 52d: the list keeps to the field).
const SIDES: [&str; 5] = ["Die", "Punch", "Left", "Right", "Centre"];
const SIDE_SAYS: [&str; 5] = [
    "the wire runs inside the outline",
    "the wire runs outside the outline",
    "an open run's kerf left of travel",
    "an open run's kerf right of travel",
    "a slit along the run's line (the kerf burns both sides)",
];
const SIDE_OF: [WireSide; 5] = [WireSide::Die, WireSide::Punch, WireSide::Left, WireSide::Right, WireSide::Centre];
const COMPS: [&str; 3] = ["In computer (offset path)", "In control (G41/G42)", "Wear (G41/G42)"];
const COMP_OF: [Compensation; 3] = [Compensation::Computer, Compensation::Control, Compensation::Wear];

/// #4243: the offset mode, and the command door's own refusal under it
/// while the draft holds a setting that the control's offset cannot ride.
fn compensation_field(ui: &mut Ui, p: &mut WireContourOp) {
    let mut ci = COMP_OF.iter().position(|c| *c == p.compensation).unwrap_or(0);
    prop_row(ui, "Compensation", |ui| combo(ui, "wire.comp", &mut ci, &COMPS));
    p.compensation = COMP_OF.get(ci).copied().unwrap_or_default();
    hint(ui, "in computer: the wire-centre path is posted; in control: the part contour is posted under G41 / G42 and each register holds its pass's kerf offset; wear: the wire-centre path is posted under G41 / G42 and the register holds only the wear delta");
    // #6300: the state word only; the reason is an Issues row (edm_reasons).
    if operation::wire_comp::refusal(p).is_some() {
        consequence(ui, "Not allowed with these settings - see Issues");
    }
}

/// Geometry: the side and the threading point (from the setup's start
/// holes, slice 52d).
fn geometry(ui: &mut Ui, world: &World, p: &mut WireContourOp, cx: &Cx<'_>) {
    let u = cx.u;
    let mut si = SIDE_OF.iter().position(|s| *s == p.side).unwrap_or(0);
    prop_row(ui, "Side", |ui| combo(ui, "wire.side", &mut si, &SIDES));
    p.side = SIDE_OF.get(si).copied().unwrap_or(WireSide::Die);
    if let Some(says) = SIDE_OF.iter().position(|s| *s == p.side).and_then(|i| SIDE_SAYS.get(i)) {
        super::layout::grammar::line(ui, says);
    }
    // S2 of the final review: a start goes in only at the event of a
    // choice - the profile picked or the side changed on the page, away
    // from what is stored - never from drawing, Revert or a reopened group.
    if chosen(ui, p, cx) {
        start::fill(world, p, cx);
    }
    // Flow slice 52d: a start that is a setup's start hole says which; one
    // beside the stock is no hole and says so (52h).
    let from = start::take(world, p, cx);
    let (edge, hole): (Vec<&str>, Vec<&str>) = from.iter().map(String::as_str).partition(|w| *w == start::FROM_EDGE);
    super::start_exit_rows::wire_start_group(ui, u, &mut p.picks, hole.first().copied(), edge.first().copied());
    start::rows(ui, world, p, cx);
    hint(ui, "pick the one closed profile to cut; the wire is threaded at the start hole - inside the profile for a die, outside it for a punch; a closing overlap rides the cut past its seam that far before the lead-out, to burn over the start (not with tabs)");
}

/// Entry and exit: the lead, the closing overlap, the run-out clearance
/// and the exit.
fn leads(ui: &mut Ui, u: Unit, p: &mut WireContourOp) {
    let WireContourOp { picks, clearance, overlap, lead_arc_radius, .. } = p;
    // #3991: a tangent arc lead-in and lead-out; off is the straight lead.
    let mut on = lead_arc_radius.is_some();
    check_row(ui, "Tangent arc lead-in and lead-out", &mut on);
    match (on, lead_arc_radius.as_mut()) {
        (true, Some(r)) => {
            prop_row(ui, "Lead arc radius", |ui| num(ui, u, r));
        }
        (true, None) => *lead_arc_radius = Some(operation::DEFAULT_LEAD_ARC_RADIUS),
        (false, _) => *lead_arc_radius = None,
    }
    hint(ui, "on: the wire enters and leaves the profile on a tangent arc, so it does not stop at the entry; the radius must be over wire radius + gap, the start hole more than twice the radius off the path - a selected DXF profile only");
    // #3216: the closing overlap rides the seam over.
    prop_row(ui, "Closing overlap", |ui| num(ui, u, overlap));
    prop_row(ui, "Run-out clearance", |ui| num(ui, u, clearance));
    hint(ui, "or pick one open run reaching the stock's edge at both ends (a cut-off, a slot): left / right puts the kerf beside its travel, centre cuts a slit along the run itself with the kerf on both sides; each pass is threaded outside the stock the run-out clearance off its edge");
    super::start_exit_rows::wire_exit_group(ui, u, picks);
}

/// Accuracy and output: the offset mode, the sharp inside corners and the
/// 4-axis cut's verify tolerance.
fn accuracy(ui: &mut Ui, u: Unit, p: &mut WireContourOp) {
    compensation_field(ui, p);
    // #3207: sharp inside corners keep the wire's own radius.
    check_row(ui, "Sharp inside corners at the wire radius", &mut p.sharp_corners);
    hint(ui, "on: an inside corner tighter than the wire is cut, and keeps the wire radius + gap - the leftover is said as a note; off refuses it");
    // #1170: the verify tolerance of the 4-axis cut.
    if let Some(f) = p.four_axis.as_mut() {
        prop_row(ui, "Verify tolerance", |ui| num(ui, u, &mut f.verify_tolerance));
        hint(ui, "a lofted model is made of flat facets that stand a little past its true surface; state the tolerance the model was faceted at and the check before posting lets the wire into the facets by that much, and says how much it used; 0 checks the facets as they are");
    }
}

pub(super) fn fields(ui: &mut Ui, world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let (u, tab) = (cx.u, cx.tab);
    let OpParams::WireContour(p) = params else {
        return;
    };
    match tab {
        // A wire cut states no feed: the control's condition sets it (#532).
        SEC_FEEDS => super::layout::grammar::value(ui, "Feed", "set by the machine's condition"),
        SEC_GEO => geometry(ui, world, p, cx),
        SEC_LEADS => leads(ui, u, p),
        SEC_ACCURACY => accuracy(ui, u, p),
        SEC_TABS => tabs::fields(ui, world, p, cx),
        SEC_TAPER => taper::fields(ui, world, p, cx),
        t if t == SEC_PASSES || t == adv(SEC_PASSES) => passes::fields(ui, world, p, cx),
        _ => {}
    }
}

/// S2: the stored operation's name, profile and side, while the draft is
/// a Wire Contour (the page's choice events compare with them).
pub(super) fn base_of(state: &crate::state::State) -> Option<(String, SrcRef, Option<WireSide>)> {
    if !matches!(state.op_ui.params, OpParams::WireContour(_)) {
        return None;
    }
    let base = state.op_ui.base.as_deref()?;
    let side = match &base.params {
        OpParams::WireContour(w) => Some(w.side),
        _ => None,
    };
    Some((state.op_ui.name.clone(), base.src.clone(), side))
}

/// S2: whether the profile or the side changed on the page since the last
/// frame, to something else than what is stored: a choice. The first frame
/// of a page (a reopened group) and a Revert (back to what is stored) are
/// none.
fn chosen(ui: &Ui, p: &WireContourOp, cx: &Cx<'_>) -> bool {
    let Some((name, base_src, base_side)) = cx.wire_base.as_ref() else { return false };
    let now = (cx.op_src.clone(), p.side);
    let key = egui::Id::unique(("wire.start.choice", name.as_str()));
    let seen: Option<(SrcRef, WireSide)> = ui.ctx().data_mut(|d| d.get_temp(key));
    ui.ctx().data_mut(|d| d.insert_temp(key, now.clone()));
    let stored = *base_src == now.0 && *base_side == Some(now.1);
    seen.is_some_and(|s| s != now) && !stored
}
