//! The Wire Contour's start hole from the setup (flow slice 52d): a die
//! (a punch) without a start pick takes the one start hole of its setup
//! that stands inside (outside) its profile, copies its X Y into its own
//! start pick, and says which hole it is; with none or several the Geometry
//! group asks, with a list of the setup's holes on that side.
//!
//! The pick is the page draft's: Apply (or Generate) stores it as one
//! undoable command; the operation keeps its own threading point, so an
//! older build posts the same program.
//!
//! Provenance: our own UI over `operation::wire_defaults` (general wire
//! EDM practice: a die is threaded in its slug, a punch outside it).

use super::super::fields::*;
use super::super::layout::grammar;
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::wire_defaults::{self, Hole};
use camcraft_app::operation::WireContourOp;
use camcraft_app::path_picks::PathPick;

/// The row that asks for a start hole.
pub(crate) const START_HOLE: &str = "Start hole";
/// The list's first entry: none chosen yet.
const CHOOSE: &str = "Choose a start hole";

/// A punch's start that stands outside the stock, in the Start row.
pub(crate) const FROM_EDGE: &str = "= from the stock's edge";
/// What a punch with no start says when no rule can choose one.
pub(crate) const PUNCH_NOT_SET: &str = "not set: pick a start hole or a place on the stock's edge, outside the part";

/// The main cut's kerf offset: the mounted wire's radius plus its
/// condition's gap; `None` when either is not stated.
fn kerf(world: &World, p: &WireContourOp, cx: &Cx<'_>) -> Option<f64> {
    let conds = super::plan::conditions(world, cx.op_ctx.as_deref());
    let wire = cx.tool.filter(|t| t.kind == camcraft_app::tools::ToolKind::Wire).map(|t| t.diameter);
    super::plan::kerf(&conds, wire, &p.condition).map(|(r, g)| r + g)
}

/// The hole that stands under the draft's start pick in the setup (B4:
/// its setup-frame point, never its stored part-frame numbers).
fn hole_at(holes: &[Hole], at: Point2) -> Option<&Hole> {
    holes.iter().find(|h| (h.xy[0] - at.x).abs() < 1e-9 && (h.xy[1] - at.y).abs() < 1e-9)
}

/// The start a deliberate choice fills (S2 of the final review): the one
/// fitting hole of the setup, or a punch's start from the stock's edge.
/// Only called at the event of a choice (a profile picked, the side
/// changed, the button pressed) while the start is unset: never from
/// drawing, Revert or a reopened group. True when a start went in.
pub(super) fn fill(world: &World, p: &mut WireContourOp, cx: &Cx<'_>) -> bool {
    if p.side.is_open_side() || !p.picks.start.is_empty() || matches!(cx.op_src, SrcRef::Stock) {
        return false;
    }
    let setup = cx.op_ctx.as_deref();
    let Some(profile) = wire_defaults::profile(world, setup, cx.tool_name, cx.op_src, p) else { return false };
    match wire_defaults::holes_on_side(world, setup, p.side, &profile).as_slice() {
        [one] => wire_defaults::take_hole(p, one),
        // Flow slice 52g: a punch with no hole outside it starts from the
        // stock's edge, when the stock and the kerf say where.
        [] if p.side == camcraft_app::operation::WireSide::Punch => {
            let Some(at) = kerf(world, p, cx).and_then(|k| wire_defaults::edge_start(world, setup, &profile, k)) else { return false };
            p.picks.start = vec![PathPick::xy(Point2::new(at[0], at[1]))];
        }
        _ => return false,
    }
    true
}

/// The Start row's words: "start hole 1", "start hole 1, Drill1 of
/// Setup1", or a punch's start from the stock's edge; `None`: the start
/// is the user's own pick, or open. It writes nothing (S2).
pub(super) fn take(world: &World, p: &WireContourOp, cx: &Cx<'_>) -> Option<String> {
    if p.side.is_open_side() {
        return None;
    }
    let setup = cx.op_ctx.as_deref();
    let at = p.picks.start.first().map(|s| s.xy)?;
    let all: Vec<Hole> = camcraft_app::start_hole_tie::placed(world, setup)
        .into_iter()
        .filter_map(|h| h.xy.map(|xy| Hole { number: h.number, hole: h.hole, xy }))
        .collect();
    // A setup's hole names itself first; a punch's start outside the stock
    // that is no hole is a start from the stock's edge.
    hole_at(&all, at).map(|h| h.words(world)).or_else(|| {
        (p.side == camcraft_app::operation::WireSide::Punch && wire_defaults::outside_stock(world, setup, [at.x, at.y])).then(|| FROM_EDGE.to_owned())
    })
}

/// The button that starts a punch from the stock's edge (S2: a deliberate
/// choice, on the row that says the start is not set).
pub(crate) const EDGE_BUTTON: &str = "Start from the stock's edge";

/// Under the Start row, while the start is open: what is missing, or the
/// list of the setup's holes on the threading side to choose from; the
/// holes that stand on their side in this setup, by name (B4).
pub(super) fn rows(ui: &mut Ui, world: &World, p: &mut WireContourOp, cx: &Cx<'_>) {
    if p.side.is_open_side() || !p.picks.start.is_empty() || matches!(cx.op_src, SrcRef::Stock) {
        return;
    }
    let setup = cx.op_ctx.as_deref();
    let name = wire_defaults::setup_name(world, setup);
    let who = if name.is_empty() { "the setup".to_owned() } else { name.clone() };
    for n in wire_defaults::holes_on_their_side(world, setup) {
        grammar::fact(ui, &format!("start hole {n} of {who} stands on its side in this setup (the part is turned onto a side) - it is no start here"));
    }
    for n in wire_defaults::holes_saved_before(world, setup) {
        grammar::fact(ui, &format!("start hole {n} was saved by an earlier test version: set its place again"));
    }
    let Some(profile) = wire_defaults::profile(world, setup, cx.tool_name, cx.op_src, p) else { return };
    // B4: a drilled hole on the threading side in a setup that turns or
    // flips the part is no start to take yet; the row says what to do.
    for words in wire_defaults::turned_drilled_on_side(world, setup, p.side, &profile) {
        grammar::fact(ui, &words);
    }
    let holes = wire_defaults::holes_on_side(world, setup, p.side, &profile);
    let inside = if p.side == camcraft_app::operation::WireSide::Die { "inside" } else { "outside" };
    if holes.is_empty() && p.side == camcraft_app::operation::WireSide::Punch {
        grammar::fact(ui, PUNCH_NOT_SET);
        if crate::egui_app::layout::kit_button(ui, true, true, EDGE_BUTTON).clicked() {
            fill(world, p, cx);
        }
        return;
    }
    if holes.is_empty() {
        // Second read: said only when it is true (no hole that the row names).
        if let Some(line) = wire_defaults::none_on_side_said(world, setup, p.side, &profile) {
            grammar::fact(ui, &line);
        }
        return;
    }
    if let [one] = holes.as_slice() {
        // One hole and no start (the user cleared it): taking it is a choice.
        if crate::egui_app::layout::kit_button(ui, true, true, format!("Take {}", one.words(world))).clicked() {
            wire_defaults::take_hole(p, one);
        }
        return;
    }
    // Several: the user chooses one (G4: the one hint while the group waits).
    let mut names = vec![CHOOSE.to_owned()];
    names.extend(holes.iter().map(|h| format!("{} \u{b7} X {:.3} Y {:.3}", h.words(world), h.xy[0], h.xy[1])));
    let mut idx = 0;
    prop_row(ui, START_HOLE, |ui| combo_owned(ui, START_HOLE, &mut idx, &names));
    if let Some(h) = idx.checked_sub(1).and_then(|i| holes.get(i)) {
        wire_defaults::take_hole(p, h);
    }
    grammar::fact(ui, &format!("{} start holes stand {inside} the profile - choose the one to thread", holes.len()));
}
