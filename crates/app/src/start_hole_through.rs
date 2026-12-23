//! Whether a drilled hole is a way through for the wire: at every height of
//! the stock (and of the part) that the wire setup cuts, the hole's real
//! section - the cone of the drill's point included - leaves room for the
//! wire's radius and a margin. The words that say why one is not.
//! Provenance: our own threading law (cone geometry from machine-tool
//! handbooks: the point's height is the radius over tan(half the angle)).

use flecs_ecs::prelude::World;

use super::DrilledHole;
use crate::geometry::{Point3, quat_rotate_point, transform_point};
use crate::operation::OpParams;
use crate::setup_align::{alignment, part_aabb_in};
use crate::{model, setup};

/// Room (mm) beyond the wire's radius that a way through must leave.
pub const THREAD_MARGIN: f64 = 0.02;
/// The wire judged when the setup states none and its machine lists none (mm).
pub const FALLBACK_WIRE: f64 = 0.3;
/// How much of a depth is rounding (mm).
const TOL: f64 = 1e-6;

/// The wire that the start holes of `wire` are judged for, and where it comes
/// from: the largest wire of the setup's Wire Contours, else the largest wire
/// of its machine, else [`FALLBACK_WIRE`].
#[must_use]
pub fn wire_for(world: &World, wire: &str) -> (f64, String) {
    let mut most: Option<f64> = None;
    for (_, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e) else { continue };
        if matches!(op.params, OpParams::WireContour(_))
            && setup::effective(world, op.setup.as_deref()).as_deref() == Some(wire)
            && let Ok(d) = crate::operation::wire_op::wire_diameter_of(world, &op.tool).map(|d| d.max(0.0))
        {
            most = Some(most.map_or(d, |m| m.max(d)));
        }
    }
    if let Some(d) = most {
        return (d, format!("the wire of {d:.3} mm"));
    }
    let (_, mounted) = crate::machine::of_setup(world, Some(wire));
    let listed = mounted.as_ref().and_then(|m| m.edm.as_ref()).map(|edm| edm.wire_diameters.iter().copied().filter(|w| w.is_finite() && *w > 0.0).fold(0.0_f64, f64::max));
    match listed.filter(|w| *w > 0.0) {
        Some(d) => (d, format!("the largest wire of the machine, {d:.3} mm (no wire cut in {wire} yet)")),
        None => (FALLBACK_WIRE, format!("a wire of {FALLBACK_WIRE:.3} mm (no wire cut in {wire} and no wire listed by its machine yet)")),
    }
}

/// Why `h` is no way through in the setup `wire` for a wire that needs the
/// radius `need` (its radius and the margin); `None` when it is one. The
/// words follow "<label> does not go through the stock: ".
#[must_use]
pub fn short_of(world: &World, wire: Option<&str>, h: &DrilledHole, need: f64) -> Option<String> {
    let map = alignment(world, wire).unwrap_or_default();
    // The part on its side there: its top face's holes are no start at all,
    // said by B4's own words (`placed`, `holes_on_their_side`) - not here.
    if quat_rotate_point(map.rot, Point3::new(0.0, 0.0, 1.0)).z.abs() <= 1.0 - 1e-9 {
        return (!h.through).then(|| "its full diameter does not go through the part".to_owned());
    }
    // The stock the wire cuts, and the part, in the wire setup's frame.
    let boxes = [crate::setup_stock::effective_stock_aabb(world, wire), part_aabb_in(world, wire)];
    let (lo, hi) = boxes.iter().flatten().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, u), b| (l.min(b.min.z), u.max(b.max.z)));
    if !(lo.is_finite() && hi.is_finite()) {
        return Some("neither the stock nor the part of this setup is known".to_owned());
    }
    let z = |v: f64| transform_point(Point3::new(h.at[0], h.at[1], v), map.pos, map.rot).z;
    let (tip, top) = (z(h.run[0]), z(h.run[1]));
    // Up the hole, from its tip to where the drill came in.
    let up = if top >= tip { 1.0 } else { -1.0 };
    let (tip_face, top_face, face) = if up > 0.0 { (lo, hi, "bottom") } else { (hi, lo, "top") };
    let came_in = (top - top_face) * up;
    if came_in < -TOL {
        return Some(format!("it starts {:.3} mm inside the stock - start the drilling above it", -came_in));
    }
    let r = h.diameter * 0.5;
    // How far the tip went past the far face.
    let past = (tip_face - tip) * up;
    let deeper = if need < r { h.point * need / r - past } else { f64::INFINITY };
    let help = if deeper.is_finite() { format!(" - drill at least {:.3} mm deeper", deeper.max(0.0) + 0.001) } else { " - drill it larger than the wire".to_owned() };
    if past < -TOL {
        return Some(format!("it ends {:.3} mm above the {face}{help}", -past).replace("above the top", "below the top"));
    }
    let open = if h.point <= 0.0 || past >= h.point { r } else { r * past.max(0.0) / h.point };
    (open < need - TOL).then(|| format!("it leaves only {:.3} mm for the wire at the {face}{help}", 2.0 * open))
}

/// Whether `h` is a way through for the wire needing the radius `need` in
/// the setup `wire` ([`short_of`] says why not).
#[must_use]
pub fn goes_through(world: &World, wire: Option<&str>, h: &DrilledHole, need: f64) -> bool {
    short_of(world, wire, h, need).is_none()
}

/// Whether `h` went through the part at all (its tip past the part's far
/// face): only such a hole gets the words when it is no way through - a
/// blind hole of the part is not meant as a start.
#[must_use]
pub fn meant_through(world: &World, wire: Option<&str>, h: &DrilledHole) -> bool {
    let map = alignment(world, wire).unwrap_or_default();
    let Some(part) = part_aabb_in(world, wire) else { return false };
    let z = |v: f64| transform_point(Point3::new(h.at[0], h.at[1], v), map.pos, map.rot).z;
    let (tip, top) = (z(h.run[0]), z(h.run[1]));
    if top >= tip { tip <= part.min.z + TOL } else { tip >= part.max.z - TOL }
}
