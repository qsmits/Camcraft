//! What a wire can thread through, and what a drilling takes from a plate
//! (second read of the final review): one law in one place, read by the
//! start check (the Review rows), the tab law (`others::holes`) and the
//! threading words of the posts (`threads_outside`).
//!
//! - A passage is clear for the wire's radius plus [`MARGIN`] over the
//!   whole height of the plate: a drilled hole whose full diameter goes
//!   through, a start hole of the setup (tied or set by hand), or an
//!   opening of the part model clear at every judged height. A blind hole,
//!   a spot, a start on a hole's wall, or an opening seen at one height
//!   only, is no passage.
//! - A drilling takes its real shape at its real depth: the drill's cone
//!   to the depth it reached (a spot is a small cone), the widest section
//!   carried through the plate, rounded up by [`SAFE`]. A depth or a point
//!   angle that is not known takes the full diameter.
//! - A start is outside the stock only when the whole wire with the margin
//!   is: in between, it touches the plate's edge - neither.
//!
//! Provenance: plain 2D distance and region geometry over general wire
//! EDM practice (the wire is threaded through a hole that goes through, or
//! in the air outside the plate); a drill's point is a cone of its stated
//! angle (machine-tool handbooks). Our own code.

use flecs_ecs::prelude::*;

use crate::model;
use crate::start_hole_tie::DrilledHole;

use super::super::types::OpParams;
use super::others::near;

/// Room (mm) beyond the wire's radius that a passage must leave.
pub const MARGIN: f64 = crate::start_hole_tie::THREAD_MARGIN;

/// How much (mm) a drilling's footprint is rounded up (the safe side).
const SAFE: f64 = 1e-3;

/// The radius a drilling takes from the plate, carried through it; `None`
/// when it reached no steel.
pub(super) fn footprint(h: &DrilledHole) -> Option<f64> {
    let r = h.diameter * 0.5;
    match (h.reach, h.cone) {
        (Some(reach), _) if reach <= 0.0 => None,
        (Some(reach), Some(cone)) if cone > 0.0 && reach < cone => Some(r * reach / cone + SAFE),
        _ => Some(r + SAFE),
    }
}

/// Where a start stands, for the threading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// The whole wire, with the margin, is outside the stock.
    Outside,
    /// Neither inside nor outside: the wire touches the plate's edge.
    Edge,
    /// In the stock on a clear passage.
    Known,
    /// In the stock, on steel or on no passage known.
    Unknown,
}

/// Where the start `pick` of the operation `e` stands; `None` when no
/// stock is stated (nothing new is said).
pub(super) fn place(world: &World, e: &Entity, op: &crate::schema::Operation, w: &crate::operation::WireContourOp, pick: [f64; 2]) -> Option<Place> {
    let setup = op.setup.as_deref();
    let s = crate::setup_stock::effective_stock_aabb(world, setup)?;
    let wire = super::super::wire_op::condition_of(world, setup, &op.tool, w).map_or(0.0, |c| c.wire_diameter);
    let need = wire * 0.5 + MARGIN;
    let dx = (s.min.x - pick[0]).max(pick[0] - s.max.x).max(0.0);
    let dy = (s.min.y - pick[1]).max(pick[1] - s.max.y).max(0.0);
    let off = dx.hypot(dy);
    if off >= need {
        return Some(Place::Outside);
    }
    // Outside by less than the wire and its margin: on the edge.
    if off > 0.0 {
        return Some(Place::Edge);
    }
    Some(if passage(world, e, op, w, pick, need) { Place::Known } else { Place::Unknown })
}

/// Whether a clear passage of radius `need` stands at `pick` in the plate.
fn passage(world: &World, e: &Entity, op: &crate::schema::Operation, w: &crate::operation::WireContourOp, pick: [f64; 2], need: f64) -> bool {
    let setup = op.setup.as_deref();
    // A start hole of the setup, where it stands there (the user says a
    // hole is there; a tied one is also read as its drilling below).
    if crate::start_hole_tie::placed(world, setup).iter().any(|h| h.hole.made_by.is_none() && h.xy.is_some_and(|xy| near(xy, pick))) {
        return true;
    }
    drilled(world, e, pick, need) || in_the_air(world, e, pick, need) || other_opening(world, op, w, pick, need)
}

/// Third read F6: the drilled part of the passage law alone - an earlier
/// drilling whose full diameter goes through the stock this cut's setup
/// cuts, clear for the wire and the margin at `pick`.
pub(super) fn drilled_at(world: &World, e: &Entity, op: &crate::schema::Operation, w: &crate::operation::WireContourOp, pick: [f64; 2]) -> bool {
    let wire = super::super::wire_op::condition_of(world, op.setup.as_deref(), &op.tool, w).map_or(0.0, |c| c.wire_diameter);
    drilled(world, e, pick, wire * 0.5 + MARGIN)
}

fn drilled(world: &World, e: &Entity, pick: [f64; 2], need: f64) -> bool {
    let mine = crate::program_entry::effective_setup(world, e);
    for (key, other) in crate::setup::operation_order(world) {
        if other == *e {
            break;
        }
        let drills = model::operation_of(world, &other).is_some_and(|o| matches!(o.params, OpParams::Drill { .. }) && !o.suppressed);
        if !drills {
            continue;
        }
        // Third read R6: a way through the stock the wire setup cuts, its
        // real section (the point's cone included) clear for the wire.
        // The wire off the hole's axis needs that much more of the section.
        for h in crate::start_hole_tie::drilled_by(world, &key, &other) {
            let Some(a) = crate::start_hole_tie::in_setup(world, mine.as_deref(), h.at) else { continue };
            let off = (a[0] - pick[0]).hypot(a[1] - pick[1]);
            if off + need <= h.diameter * 0.5 && crate::start_hole_tie::goes_through(world, mine.as_deref(), &h, off + need) {
                return true;
            }
        }
    }
    false
}

/// Third read: an earlier wire cut of this plate already took the piece
/// out around `pick` (a finish after the rough): the start is in the air.
fn in_the_air(world: &World, e: &Entity, pick: [f64; 2], need: f64) -> bool {
    let at = crate::geo2d::Point2::new(pick[0], pick[1]);
    super::others::earlier_cuts(world, e).ok().and_then(|x| x.wire_taken).is_some_and(|t| t.offset(-need).is_ok_and(|r| r.contains(at)))
}

/// Third read: an opening of the part model, clear at every judged height,
/// that is ANOTHER opening than the profile this operation cuts (compared
/// by geometry, whatever way the profile was picked). The opening this cut
/// makes is solid stock until it is cut: never a passage.
fn other_opening(world: &World, op: &crate::schema::Operation, w: &crate::operation::WireContourOp, pick: [f64; 2], need: f64) -> bool {
    use crate::geo2d::{Point2, Region};
    let setup = op.setup.as_deref();
    // Not readable: the opening cannot be told from this cut's - none counts.
    let Some(profile) = super::super::wire_defaults::profile(world, setup, &op.tool, &op.src, w).and_then(|l| Region::new(vec![l]).ok()) else {
        return false;
    };
    let Ok(hs) = super::super::resolve_params(world, setup, Some(&op.src), &op.params) else { return false };
    let Ok(sections) = super::drawn_sections(world, op, &hs, crate::setup_stock::effective_stock_facets(world, setup).filter(|f| !f.is_empty()).as_deref()) else { return false };
    let at = Point2::new(pick[0], pick[1]);
    let this_cut = |o: &Region| {
        let both = o.intersect(&profile).map_or(0.0, |r| r.area());
        both >= 0.9 * o.area() && both >= 0.9 * profile.area()
    };
    !sections.is_empty()
        && sections.iter().all(|s| {
            let clear = s.part.offset(need).is_ok_and(|grown| !grown.contains(at));
            // The opening around the start: a hole loop of the section.
            let opening = s.part.loops().iter().filter(|l| l.area() < 0.0).filter_map(|l| Region::new(vec![l.clone()]).ok()).find(|r| r.contains(at));
            clear && opening.is_some_and(|o| !this_cut(&o))
        })
}

/// Whether the start `at` of `op` is threaded in the air outside the stock
/// (the posts' threading words): the whole wire with the margin outside.
#[must_use]
pub fn threads_outside(world: &World, op: &crate::schema::Operation, at: [f64; 2]) -> bool {
    let OpParams::WireContour(w) = &op.params else { return false };
    let Some(s) = crate::setup_stock::effective_stock_aabb(world, op.setup.as_deref()) else { return false };
    let wire = super::super::wire_op::condition_of(world, op.setup.as_deref(), &op.tool, w).map_or(0.0, |c| c.wire_diameter);
    let dx = (s.min.x - at[0]).max(at[0] - s.max.x).max(0.0);
    let dy = (s.min.y - at[1]).max(at[1] - s.max.y).max(0.0);
    dx.hypot(dy) >= wire * 0.5 + MARGIN
}

/// The Review rows of the wire cuts: a start in steel on no passage known
/// (a wire cannot be threaded in a solid plate), a start whose wire
/// touches the plate's edge, and an untied start hole saved by the earlier
/// test version in a setup that turns the part. Rows, never refusals: the
/// post still writes. Nothing new without a stated stock or for an open run.
#[must_use]
pub fn start_warnings(world: &World) -> Vec<crate::posting::GateWarning> {
    let mut out = Vec::new();
    for (name, e) in crate::setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e) else { continue };
        let OpParams::WireContour(w) = &op.params else { continue };
        if op.suppressed || w.side.is_open_side() {
            continue;
        }
        let Some(pick) = w.picks.start.first().map(|s| [s.xy.x, s.xy.y]) else { continue };
        let label = model::operation_label(world, &name, &e);
        let (kind, message) = match place(world, &e, &op, w, pick) {
            Some(Place::Unknown) => ("wire_start_unknown", format!("{label}: no start hole is known at X{:.3} Y{:.3}: make sure that it is drilled", pick[0], pick[1])),
            Some(Place::Edge) => (
                "wire_start_edge",
                format!("{label}: the wire touches the edge of the plate at X{:.3} Y{:.3}: move the start clear of the plate, or onto a start hole", pick[0], pick[1]),
            ),
            _ => continue,
        };
        out.push(crate::posting::GateWarning { op: name, kind, message });
    }
    for setup in crate::setup::names(world) {
        for h in crate::start_hole_tie::placed(world, Some(&setup)).into_iter().filter(|h| h.legacy) {
            let message = format!("{setup}: start hole {} was saved by an earlier test version: set its place again", h.number);
            out.push(crate::posting::GateWarning { op: setup.clone(), kind: "wire_start_hole_legacy", message });
        }
    }
    out
}
