//! The tie between a start hole of a wire EDM setup and the drilled hole that
//! makes it (flow slice 50, flow v2 4.3): "2 · Drill1 of Setup1". Derived on
//! each read from the operation as it stands, so nothing has to be kept in
//! step: an undo of a deletion makes the tie whole again. A tie names its
//! operation by its key, which a rename keeps; a copy of the operation has
//! another key and makes no start hole. A tie that does not hold is said by
//! name and stays as it is: it never moves to another hole.
//! Provenance: our own design (flow v2 4.3 and 4.4); a wire is threaded
//! through a drilled hole in general wire EDM practice.

use flecs_ecs::prelude::{Entity, World};

use crate::cl::MoveKind;
use crate::geometry::{Point3, quat_rotate_point, transform_point};
use crate::operation::{OpParams, OpType};
use crate::schema::Location;
use crate::setup_align::{alignment, inverse, part_aabb_in};
use crate::setup_start_holes::StartHole;
use crate::{active_program, model, setup};

/// Two points this near are one hole (mm).
pub const SAME_HOLE: f64 = 0.01;
/// How much of a depth is rounding (mm).
const DEPTH_TOL: f64 = 1e-6;
/// The point of a drill that states none: 118 degrees (machine-tool handbooks).
const STANDARD_POINT_DEG: f64 = 118.0;

/// A drilled hole that a start hole can be tied to.
#[derive(Clone, Debug, PartialEq)]
pub struct DrilledHole {
    /// The operation's key, and the name that the user sees.
    pub op: String,
    pub label: String,
    pub setup: String,
    /// In the part frame, mm.
    pub at: [f64; 2],
    pub diameter: f64,
    /// Its full diameter goes through the whole part.
    pub through: bool,
    /// How deep the drill reached into the part from its top face (mm);
    /// `None` when the part's height is not known.
    pub reach: Option<f64>,
    /// The height of the drill's point (mm); `None` when its angle is not
    /// stated (the plate law then takes the full diameter).
    pub cone: Option<f64>,
    /// Part frame Z of the drill's tip and of where it came in: a wire
    /// setup reads the hole's real section against the stock it cuts
    /// ([`goes_through`]).
    pub run: [f64; 2],
    /// The height of the drill's point (mm), the standard point when its
    /// angle is not stated; 0 for a flat one.
    pub point: f64,
}

#[path = "start_hole_through.rs"]
mod through;
pub use through::{FALLBACK_WIRE, THREAD_MARGIN, goes_through, meant_through, short_of, wire_for};

/// From the frame of the setup `declared` to the part; `None` when the part
/// stands on its side there, for an x and y of the part names no hole then.
fn to_part(world: &World, declared: Option<&str>) -> Option<Location> {
    let back = alignment(world, declared).map_or_else(Location::default, inverse);
    let up = quat_rotate_point(back.rot, Point3::new(0.0, 0.0, 1.0));
    (up.z.abs() > 1.0 - 1e-9).then_some(back)
}

/// The point `xy` of the setup `declared`, in the part frame.
#[must_use]
pub fn in_part(world: &World, declared: Option<&str>, xy: [f64; 2]) -> Option<[f64; 2]> {
    let map = to_part(world, declared)?;
    let p = transform_point(Point3::new(xy[0], xy[1], 0.0), map.pos, map.rot);
    Some([p.x, p.y])
}

/// The part point `xy` (a start hole as stored) in the frame of the setup
/// `declared`: where the wire threads it there (final review B4). `None`
/// when the part stands on its side there - its top face's holes are no
/// start then. The one conversion every reader of a start hole takes.
#[must_use]
pub fn in_setup(world: &World, declared: Option<&str>, xy: [f64; 2]) -> Option<[f64; 2]> {
    let map = alignment(world, declared).unwrap_or_default();
    let up = quat_rotate_point(map.rot, Point3::new(0.0, 0.0, 1.0));
    if up.z.abs() <= 1.0 - 1e-9 {
        return None;
    }
    let p = transform_point(Point3::new(xy[0], xy[1], 0.0), map.pos, map.rot);
    Some([p.x, p.y])
}

/// One start hole of a setup as its readers take it: its number (1-based,
/// the order of the setup's list), the hole as stored (part frame) and
/// where it stands in the setup's frame (`None`: the part stands on its
/// side there).
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub number: usize,
    pub hole: StartHole,
    pub xy: Option<[f64; 2]>,
    /// An untied hole saved by the earlier test version (no part-frame
    /// mark) in a setup that turns or flips the part: its X Y may be the
    /// setup's, so it is not placed (`xy` is `None`) and stands for review.
    pub legacy: bool,
}

/// The start holes of the setup `declared` (or the effective one), each
/// placed in that setup's frame by [`in_setup`].
#[must_use]
pub fn placed(world: &World, declared: Option<&str>) -> Vec<Placed> {
    let Some(name) = setup::effective(world, declared) else { return Vec::new() };
    crate::setup_start_holes::of(world, &name)
        .into_iter()
        .enumerate()
        .map(|(i, hole)| {
            let legacy = hole.legacy && hole.made_by.is_none() && turns(world, Some(&name));
            let xy = if legacy { None } else { in_setup(world, Some(&name), hole.at) };
            Placed { number: i.saturating_add(1), xy, hole, legacy }
        })
        .collect()
}

/// The words of a start hole, the one label every place shows it with:
/// "start hole 2", or "start hole 2, Drill1 of Setup1" when a drilling
/// makes it - named with the setup the DRILLING machines in (its
/// effective setup), never the wire's.
#[must_use]
pub fn label(world: &World, number: usize, hole: &StartHole) -> String {
    let Some(tie) = &hole.made_by else { return format!("start hole {number}") };
    match model::find_by_name(world, &tie.op).filter(|e| model::is_operation(world, e)) {
        Some(e) => {
            let name = model::operation_label(world, &tie.op, &e);
            match crate::program_entry::effective_setup(world, &e) {
                Some(setup) => format!("start hole {number}, {name} of {setup}"),
                None => format!("start hole {number}, {name}"),
            }
        }
        None => format!("start hole {number}, {}", tie.op),
    }
}

/// [`label`] of a placed hole.
#[must_use]
pub fn hole_words(world: &World, _wire: &str, p: &Placed) -> String {
    label(world, p.number, &p.hole)
}

/// Whether the setup `declared` turns or flips the part (B4): its
/// alignment does not carry the part's X and Y axes onto the setup's own.
/// A part on its side counts as turned.
#[must_use]
pub fn turns(world: &World, declared: Option<&str>) -> bool {
    let at = |xy: [f64; 2]| in_setup(world, declared, xy);
    match (at([0.0, 0.0]), at([1.0, 0.0]), at([0.0, 1.0])) {
        (Some(o), Some(x), Some(y)) => !(near([x[0] - o[0], x[1] - o[1]], [1.0, 0.0]) && near([y[0] - o[0], y[1] - o[1]], [0.0, 1.0])),
        _ => true,
    }
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= SAME_HOLE
}

/// The holes that the Drill operation `entity` makes, from its own toolpath.
/// Empty for another kind, without a toolpath, for a tilted one, and in a setup
/// where the part stands on its side. `deep`: also read each hole's reach,
/// which may recognise the holes of its source (the wire laws only - not
/// the rows that the UI draws each frame; there it stays `None`).
fn drilled(world: &World, key: &str, entity: &Entity, deep: bool) -> Vec<DrilledHole> {
    let Some(op) = model::operation_of(world, entity).filter(|op| op.params.kind() == OpType::Drill && op.params.tilt().is_none()) else {
        return Vec::new();
    };
    let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t)).filter(|t| t.diameter.is_finite() && t.diameter > 0.0);
    let (Some(tool), Some(path), Some(map)) = (tool, model::toolpath_of(world, entity), to_part(world, op.setup.as_deref())) else {
        return Vec::new();
    };
    // (x, y, the highest start, the lowest end) of each place that it plunges.
    let mut places: Vec<([f64; 2], f64, f64)> = Vec::new();
    for m in path.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.arc.is_none()) {
        let at = [m.to.x, m.to.y];
        let plunge = near(at, [m.from.x, m.from.y]) && m.to.z < m.from.z;
        if !plunge || ![at[0], at[1], m.to.z, m.from.z].iter().all(|v| v.is_finite()) {
            continue;
        }
        match places.iter_mut().find(|(p, ..)| near(*p, at)) {
            Some((_, top, end)) => (*top, *end) = (top.max(m.from.z), end.min(m.to.z)),
            None => places.push((at, m.from.z, m.to.z)),
        }
    }
    let radius = tool.diameter * 0.5;
    let stated = tool.tip_angle.is_finite() && tool.tip_angle > 0.0;
    let point = if stated { tool.tip_angle } else { STANDARD_POINT_DEG };
    let height = if point >= 180.0 { 0.0 } else { radius / (point * 0.5).to_radians().tan() };
    let cone = stated.then_some(height);
    let part = part_aabb_in(world, op.setup.as_deref());
    // Third read R6: the depth of a spot is read from the top of the
    // material at the drilling - the entry surface of the hole it drills
    // (its own list, else the holes of its source) - never from the box of
    // all parts (a taller part elsewhere), nor from its R plane. Not known:
    // no reach, and the plate law takes the full diameter (the safe side).
    let mut entries: Vec<([f64; 2], f64)> = match &op.params {
        OpParams::Drill { holes, .. } if deep => holes.iter().map(|h| ([h.xy.x, h.xy.y], h.entry_z)).collect(),
        _ => Vec::new(),
    };
    if deep && entries.is_empty() {
        let found = crate::operation::holes_of(world, op.setup.as_deref(), &op.src).unwrap_or_default();
        entries = found.iter().map(|h| ([h.xy.x, h.xy.y], h.entry_z)).collect();
    }
    let entry = |at: [f64; 2]| entries.iter().find(|(p, z)| near(*p, at) && z.is_finite()).map(|(_, z)| *z);
    let label = model::operation_label(world, key, entity);
    let of = setup::effective(world, op.setup.as_deref()).unwrap_or_default();
    places
        .into_iter()
        .map(|(at, top, end)| {
            let p = transform_point(Point3::new(at[0], at[1], 0.0), map.pos, map.rot);
            let through = part.is_some_and(|b| end + height <= b.min.z + DEPTH_TOL && top >= b.max.z - DEPTH_TOL);
            let reach = entry(at).map(|t| t - end);
            // The tip and the way in, from the drilling setup to the part frame.
            let part_z = |z: f64| transform_point(Point3::new(at[0], at[1], z), map.pos, map.rot).z;
            let run = [part_z(end), part_z(top)];
            DrilledHole { op: key.to_owned(), label: label.clone(), setup: of.clone(), at: [p.x, p.y], diameter: tool.diameter, through, reach, cone, run, point: height }
        })
        .collect()
}

/// The holes that the Drill operation `entity` (key `key`) makes, in the
/// part frame (final review B5: the hold law takes them out of the plate).
#[must_use]
pub fn drilled_by(world: &World, key: &str, entity: &Entity) -> Vec<DrilledHole> {
    drilled(world, key, entity, true)
}

/// Whether the operation of `declared` runs before the setup `wire`.
fn before(world: &World, declared: Option<&str>, wire: &str) -> bool {
    let order = setup::names(world);
    let at = |name: Option<String>| name.and_then(|n| order.iter().position(|o| *o == n));
    matches!((at(setup::effective(world, declared)), at(Some(wire.to_owned()))), (Some(a), Some(b)) if a < b)
}

/// The holes that a start hole of the setup `wire` can be tied to: a way
/// through for its wire ([`wire_for`]), drilled in a setup before it by an
/// operation of the program.
#[must_use]
pub fn sources(world: &World, wire: &str) -> Vec<DrilledHole> {
    let need = wire_for(world, wire).0 * 0.5 + THREAD_MARGIN;
    earlier_holes(world, wire).into_iter().filter(|h| goes_through(world, Some(wire), h, need)).collect()
}

/// The holes drilled through the part before the setup `wire` that are no
/// way through for its wire, each said once: "'Drill1' does not go through
/// the stock: it ends 1.400 mm above the bottom - drill at least ... deeper
/// (judged for the wire of 0.250 mm)". A blind hole of the part says nothing.
#[must_use]
pub fn not_through(world: &World, wire: &str) -> Vec<String> {
    let (d, which) = wire_for(world, wire);
    let need = d * 0.5 + THREAD_MARGIN;
    let mut out: Vec<String> = Vec::new();
    for h in earlier_holes(world, wire).into_iter().filter(|h| meant_through(world, Some(wire), h)) {
        if let Some(why) = short_of(world, Some(wire), &h, need) {
            let line = format!("'{}' does not go through the stock: {why} (judged for {which})", h.label);
            if !out.contains(&line) {
                out.push(line);
            }
        }
    }
    out
}

fn earlier_holes(world: &World, wire: &str) -> Vec<DrilledHole> {
    let mut out = Vec::new();
    for (key, entity) in setup::operation_order(world) {
        let earlier = model::operation_of(world, &entity).is_some_and(|op| before(world, op.setup.as_deref(), wire));
        if earlier && !active_program::is_suppressed(world, &entity) {
            out.extend(drilled(world, &key, &entity, false));
        }
    }
    out
}

/// The hole that makes `hole` in the setup `wire`: `None` for a hole without a
/// tie.
///
/// # Errors
/// Why the tie does not hold, with the name of the operation.
pub fn made(world: &World, wire: &str, hole: &StartHole) -> Option<Result<DrilledHole, String>> {
    let tie = hole.made_by.as_ref()?;
    Some((|| {
        let Some(entity) = model::find_by_name(world, &tie.op).filter(|e| model::is_operation(world, e)) else {
            return Err(format!("the hole operation '{}' is gone", tie.op));
        };
        let name = model::operation_label(world, &tie.op, &entity);
        let op = model::operation_of(world, &entity).ok_or_else(|| format!("'{name}' is not an operation"))?;
        if active_program::is_suppressed(world, &entity) {
            return Err(format!("'{name}' is suppressed, so it makes no hole"));
        }
        if op.params.kind() != OpType::Drill {
            return Err(format!("'{name}' does not drill holes any more"));
        }
        if !model::has_toolpath(world, &entity) {
            return Err(format!("'{name}' has no toolpath, so it makes no hole - generate it"));
        }
        if !before(world, op.setup.as_deref(), wire) {
            return Err(format!("'{name}' does not run before {wire}"));
        }
        let found = drilled(world, &tie.op, &entity, false).into_iter().find(|h| near(h.at, tie.at));
        let Some(found) = found else {
            return Err(format!("'{name}' has no hole at X{:.3} Y{:.3} any more", tie.at[0], tie.at[1]));
        };
        let (d, which) = wire_for(world, wire);
        if let Some(why) = short_of(world, Some(wire), &found, d * 0.5 + THREAD_MARGIN) {
            return Err(format!("'{name}' does not go through the stock: {why} (judged for {which})"));
        }
        if !near(hole.at, found.at) {
            return Err(format!("the start hole does not stand on the hole of '{name}'"));
        }
        Ok(found)
    })())
}

/// Why the wire cannot be threaded at the start point `xy` of an operation in
/// the setup `declared`: the start hole there is tied to a hole that is not
/// made, or one that the wire does not go through. `None` when no tied start
/// hole stands there.
#[must_use]
pub fn threading_problem(world: &World, declared: Option<&str>, xy: [f64; 2], wire_diameter: f64) -> Option<String> {
    let wire = setup::effective(world, declared)?;
    let holes = crate::setup_start_holes::of(world, &wire);
    if holes.iter().all(|h| h.made_by.is_none()) {
        return None;
    }
    let Some(at) = in_part(world, declared, xy) else {
        return Some("the start holes cannot be read: the part stands on its side in this setup".to_owned());
    };
    let hole = holes.iter().find(|h| h.made_by.is_some() && near(h.at, at))?;
    let place = format!("the start hole at X{:.3} Y{:.3}", hole.at[0], hole.at[1]);
    match made(world, &wire, hole)? {
        Err(why) => Some(format!("{place}: {why}")),
        Ok(made) if made.diameter <= wire_diameter => {
            Some(format!("{place}: the hole of '{}' is {:.3} mm, and the wire of {wire_diameter:.3} mm does not go through", made.label, made.diameter))
        }
        Ok(_) => None,
    }
}
