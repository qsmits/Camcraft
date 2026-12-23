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

/// The hole whose X Y is the draft's start pick, when one is.
fn hole_at(holes: &[Hole], at: Point2) -> Option<&Hole> {
    holes.iter().find(|h| (h.hole.at[0] - at.x).abs() < 1e-9 && (h.hole.at[1] - at.y).abs() < 1e-9)
}

/// Before the Start row: take the one fitting hole when the start is open,
/// and give the row's words when the start is a hole of the setup ("start
/// hole 1", "start hole 1, Drill1 of Setup1"); `None`: the start is the
/// user's own pick, or open.
pub(super) fn take(world: &World, p: &mut WireContourOp, cx: &Cx<'_>) -> Option<String> {
    if p.side.is_open_side() {
        return None;
    }
    let setup = cx.op_ctx.as_deref();
    let name = wire_defaults::setup_name(world, setup);
    if p.picks.start.is_empty() && !matches!(cx.op_src, SrcRef::Stock) {
        let profile = wire_defaults::profile(world, setup, cx.tool_name, cx.op_src, p)?;
        match wire_defaults::holes_on_side(world, setup, p.side, &profile).as_slice() {
            [one] => p.picks.start = vec![PathPick::xy(Point2::new(one.hole.at[0], one.hole.at[1]))],
            // Flow slice 52g: a punch with no hole outside it starts from the
            // stock's edge, when the stock and the kerf say where.
            [] if p.side == camcraft_app::operation::WireSide::Punch => {
                if let Some(at) = wire_defaults::edge_start(world, setup, &profile, kerf(world, p, cx)?) {
                    p.picks.start = vec![PathPick::xy(Point2::new(at[0], at[1]))];
                }
            }
            _ => {}
        }
    }
    let at = p.picks.start.first().map(|s| s.xy)?;
    let all: Vec<Hole> = camcraft_app::setup_start_holes::of(world, &name)
        .into_iter()
        .enumerate()
        .map(|(i, hole)| Hole { number: i.saturating_add(1), hole })
        .collect();
    // A setup's hole names itself first; a punch's start outside the stock
    // that is no hole is a start from the stock's edge.
    hole_at(&all, at).map(|h| h.words(&name)).or_else(|| {
        (p.side == camcraft_app::operation::WireSide::Punch && wire_defaults::outside_stock(world, setup, [at.x, at.y])).then(|| FROM_EDGE.to_owned())
    })
}

/// Under the Start row, while the start is open: what is missing, or the
/// list of the setup's holes on the threading side to choose from.
pub(super) fn rows(ui: &mut Ui, world: &World, p: &mut WireContourOp, cx: &Cx<'_>) {
    if p.side.is_open_side() || !p.picks.start.is_empty() || matches!(cx.op_src, SrcRef::Stock) {
        return;
    }
    let setup = cx.op_ctx.as_deref();
    let name = wire_defaults::setup_name(world, setup);
    let who = if name.is_empty() { "the setup".to_owned() } else { name.clone() };
    let Some(profile) = wire_defaults::profile(world, setup, cx.tool_name, cx.op_src, p) else { return };
    let holes = wire_defaults::holes_on_side(world, setup, p.side, &profile);
    let inside = if p.side == camcraft_app::operation::WireSide::Die { "inside" } else { "outside" };
    if holes.is_empty() && p.side == camcraft_app::operation::WireSide::Punch {
        grammar::fact(ui, PUNCH_NOT_SET);
        return;
    }
    if holes.is_empty() {
        grammar::fact(ui, &format!("no start hole of {who} stands {inside} the profile - add one on the Setup's Stock group, or type X Y"));
        return;
    }
    // Several: the user chooses one (G4: the one hint while the group waits).
    let mut names = vec![CHOOSE.to_owned()];
    names.extend(holes.iter().map(|h| format!("{} \u{b7} X {:.3} Y {:.3}", h.words(&name), h.hole.at[0], h.hole.at[1])));
    let mut idx = 0;
    prop_row(ui, START_HOLE, |ui| combo_owned(ui, START_HOLE, &mut idx, &names));
    if let Some(h) = idx.checked_sub(1).and_then(|i| holes.get(i)) {
        p.picks.start = vec![PathPick::xy(Point2::new(h.hole.at[0], h.hole.at[1]))];
    }
    grammar::fact(ui, &format!("{} start holes stand {inside} the profile - choose the one to thread", holes.len()));
}
