//! What a wire can be threaded through (#3183): the start of a Wire Contour
//! against the holes that are known in its plate.
//!
//! - A passage is clear for the wire's radius plus [`MARGIN`] over the whole
//!   height of the plate: an earlier drilling whose section leaves that room
//!   at every height (`start_hole_tie::goes_through`), a start hole that the
//!   user states without a drilling, an opening of the part that this cut
//!   does not make, or a place where the stock is already gone.
//! - A blind hole, a spot, a start on the wall of a hole, or the opening that
//!   this cut makes itself is no passage.
//! - A start is outside the stock only when the whole wire with the margin is.
//!
//! The rows of [`start_warnings`] never hold the post, and they never clear a
//! refusal. [`start_problem`] refuses.
//!
//! Provenance: plain 2D distance and region geometry over general wire EDM
//! practice (the wire is threaded through a hole that goes through, or in the
//! air outside the plate). Our own code.

use flecs_ecs::prelude::*;

use crate::geo2d::{Loop, Point2, Region};
use crate::model;
use crate::operation::{OpParams, SrcRef, WireContourOp};
use crate::posting::GateWarning;
use crate::schema::Operation;
use crate::start_hole_tie::{self as tie, SAME_HOLE, THREAD_MARGIN as MARGIN};

/// The kinds of the rows, as a client reads them.
pub const START_UNKNOWN: &str = "wire_start_unknown";
pub const START_EDGE: &str = "wire_start_edge";

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= SAME_HOLE
}

/// Where a start stands, for the threading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// The whole wire, with the margin, is outside the stock.
    Outside,
    /// The wire touches the edge of the plate.
    Edge,
    /// In the stock, on a clear passage.
    Known,
    /// In the stock, on no passage that is known.
    Unknown,
}

/// The radius that a passage must leave for the wire of `op`; `None` when its
/// wire cannot be read (the cut is refused then, by its own words).
fn need_of(world: &World, op: &Operation) -> Option<f64> {
    super::super::wire_op::wire_diameter_of(world, &op.tool).ok().filter(|d| d.is_finite() && *d > 0.0).map(|d| d * 0.5 + MARGIN)
}

/// Where the start `pick` of `e` stands; `None` when no stock or no wire is
/// stated, so nothing can be said.
fn place(world: &World, e: &Entity, op: &Operation, w: &WireContourOp, pick: [f64; 2]) -> Option<Place> {
    let s = crate::setup_stock::effective_stock_aabb(world, op.setup.as_deref())?;
    let need = need_of(world, op)?;
    let dx = (s.min.x - pick[0]).max(pick[0] - s.max.x).max(0.0);
    let dy = (s.min.y - pick[1]).max(pick[1] - s.max.y).max(0.0);
    let off = dx.hypot(dy);
    if off >= need {
        return Some(Place::Outside);
    }
    if off > 0.0 {
        return Some(Place::Edge);
    }
    let stated = || tie::placed(world, op.setup.as_deref()).iter().any(|h| h.hole.made_by.is_none() && h.xy.is_some_and(|xy| near(xy, pick)));
    let known = stated() || drilled(world, e, pick, need) || in_the_air(world, e, op, pick, need) || other_opening(world, op, w, pick, need);
    Some(if known { Place::Known } else { Place::Unknown })
}

/// An operation before this cut drills a way through the stock of this cut's
/// setup, clear for the wire at `pick`. The wire off the axis of the hole
/// needs that much more of its section.
fn drilled(world: &World, e: &Entity, pick: [f64; 2], need: f64) -> bool {
    let mine = crate::program_entry::effective_setup(world, e);
    for (key, other) in crate::setup::operation_order(world) {
        if other == *e {
            break;
        }
        if !model::operation_of(world, &other).is_some_and(|o| matches!(o.params, OpParams::Drill { .. }) && !o.suppressed) {
            continue;
        }
        for h in tie::drilled_by(world, &key, &other) {
            let Some(at) = tie::in_setup(world, mine.as_deref(), h.at) else { continue };
            let off = (at[0] - pick[0]).hypot(at[1] - pick[1]);
            if off + need <= h.diameter * 0.5 && tie::goes_through(world, mine.as_deref(), &h, off + need) {
                return true;
            }
        }
    }
    false
}

/// The stock that is left before this cut (the earlier wire cuts taken out, as
/// the wire laws take them out) stands clear of the wire at every height. A
/// stock that the laws cannot read says nothing.
fn in_the_air(world: &World, e: &Entity, op: &Operation, pick: [f64; 2], need: f64) -> bool {
    let Ok(hs) = super::super::resolve_params(world, op.setup.as_deref(), Some(&op.src), &op.params) else { return false };
    let Ok(sections) = super::model_sections(world, e, op, &hs, false) else { return false };
    let at = Point2::new(pick[0], pick[1]);
    !sections.is_empty() && sections.iter().all(|s| s.stock.as_ref().is_some_and(|st| st.offset(need).is_ok_and(|grown| !grown.contains(at))))
}

/// The one closed profile that the operation cuts; `None` when it cannot be
/// read or is not exactly one loop.
fn profile(world: &World, op: &Operation) -> Option<Loop> {
    // The outline of the stock is no profile.
    if matches!(op.src, SrcRef::Stock) {
        return None;
    }
    match super::super::material_region::region_of(world, op)?.loops() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

/// An opening of the part, clear at every judged height, that is ANOTHER one
/// than the opening that this cut makes: that one is solid until it is cut.
fn other_opening(world: &World, op: &Operation, w: &WireContourOp, pick: [f64; 2], need: f64) -> bool {
    if w.side.is_open_side() {
        return false;
    }
    let setup = op.setup.as_deref();
    let Some(profile) = profile(world, op).and_then(|l| Region::new(vec![l]).ok()) else { return false };
    let Ok(material) = super::super::material::material_of(world, setup, &op.src) else { return false };
    let Some((lo, hi)) = super::z_span(&material.facets) else { return false };
    let at = Point2::new(pick[0], pick[1]);
    let this_cut = |o: &Region| o.intersect(&profile).is_ok_and(|both| both.area() >= 0.9 * o.area() && both.area() >= 0.9 * profile.area());
    super::planes(lo, hi).into_iter().all(|z| {
        let Ok(part) = super::slice_at(&material.facets, z, "part") else { return false };
        let clear = part.offset(need).is_ok_and(|grown| !grown.contains(at));
        let opening = part.loops().iter().filter(|l| l.area() < 0.0).filter_map(|l| Region::new(vec![l.clone()]).ok()).find(|r| r.contains(at));
        clear && opening.is_some_and(|o| !this_cut(&o))
    })
}

fn start_of(w: &WireContourOp) -> Option<[f64; 2]> {
    w.picks.start.first().map(|s| [s.xy.x, s.xy.y])
}

/// Why the start of `w` cannot be threaded where it stands, by name: in a
/// setup that turns or flips the part, a start on the part-frame numbers of a
/// start hole, and not where that hole stands here. That is a start that was
/// taken before the part was turned.
pub(super) fn start_problem(world: &World, e: &Entity, op: &Operation, w: &WireContourOp) -> Option<String> {
    let setup = op.setup.as_deref();
    if w.side.is_open_side() || !tie::turns(world, setup) {
        return None;
    }
    let pick = start_of(w)?;
    let holes = tie::placed(world, setup);
    // On the place of a hole here, whatever other hole has these numbers in
    // the part (a symmetric pair).
    if holes.iter().any(|h| h.xy.is_some_and(|xy| near(xy, pick))) {
        return None;
    }
    let h = holes.into_iter().find(|h| near(h.hole.at, pick))?;
    // A drilling that is really there, or the air beside the plate. An opening
    // of the part is no answer: this cut can be the one that makes it.
    if need_of(world, op).is_some_and(|need| drilled(world, e, pick, need)) || place(world, e, op, w, pick) == Some(Place::Outside) {
        return None;
    }
    let here = h.xy.map_or_else(|| "it stands on its side here".to_owned(), |xy| format!("it stands at X{:.3} Y{:.3} here", xy[0], xy[1]));
    Some(format!(
        "this start stands where the part has {}, not where the hole stands in this turned setup ({here}) - type the start at the hole, or use a setup that does not turn the part",
        tie::label(world, h.number, &h.hole)
    ))
}

/// The Review rows of the wire cuts: a start in the stock on no passage that
/// is known, and a start whose wire touches the edge of the plate. Rows, never
/// refusals. Nothing is said without a stock, or for an open run.
#[must_use]
pub fn start_warnings(world: &World) -> Vec<GateWarning> {
    let mut out = Vec::new();
    for (name, e) in crate::setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e) else { continue };
        let OpParams::WireContour(w) = &op.params else { continue };
        if op.suppressed || w.side.is_open_side() {
            continue;
        }
        let Some(pick) = start_of(w) else { continue };
        let label = model::operation_label(world, &name, &e);
        let (kind, message) = match place(world, &e, &op, w, pick) {
            Some(Place::Unknown) => (START_UNKNOWN, format!("{label}: no start hole is known at X{:.3} Y{:.3}: make sure that it is drilled", pick[0], pick[1])),
            Some(Place::Edge) => (
                START_EDGE,
                format!("{label}: the wire touches the edge of the plate at X{:.3} Y{:.3}: move the start clear of the plate, or onto a start hole", pick[0], pick[1]),
            ),
            _ => continue,
        };
        out.push(GateWarning { op: name, kind, message });
    }
    out
}
