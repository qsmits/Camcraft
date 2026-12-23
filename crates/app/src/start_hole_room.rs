//! Where a start hole goes in a modeled opening, and the one law of its room
//! (flow slice 52h): the hole, with the kerf of the wire on the contour round
//! it, stays off each wall that the wire finishes. The Setup home's Pick, its
//! typed X and Y and the MCP `set_start_holes` read this law through the
//! command `SetStartHoles`.
//!
//! The walls are the through silhouette of the part, the same reading that a
//! Wire Contour of the whole part cuts: a blind pocket is no opening. A point
//! is x, y in the frame of the setup, as the Start pick of a Wire Contour.
//! - A round opening gives the centre of the hole that recognition finds.
//! - Each other opening gives its middle (the centroid of its area) when the
//!   hole fits there, else the point with the most room.
//! - An opening with less room is refused with both diameters.
//!
//! Provenance: our own rules over general wire EDM practice (the kerf is the
//! wire and a spark gap on each side; the wire is threaded in the waste); the
//! point with the most room is `Region::most_room` (Garcia-Castellanos and
//! Lombardo, 2007). No vendor material consulted.

use flecs_ecs::prelude::World;

use crate::commands::setup_wire;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::slice;
use crate::machine::WIRE_MATCH_MM;
use crate::operation::{self, SrcRef};
use crate::start_hole_tie::SAME_HOLE;
use crate::{model, setup_align};

/// The diameter of a start hole that states none, mm: a common size of a
/// hole made for the wire (machine-tool handbooks).
pub const START_HOLE_MM: f64 = 1.0;
/// The largest start hole that is no typing error, mm.
pub const MAX_START_HOLE_MM: f64 = 100.0;
/// The wire and the gap that stand in where the machine states none, mm.
const SPARE_WIRE: f64 = 0.3;
const SPARE_GAP: f64 = 0.05;
/// The sections of the through silhouette: as many as a Wire Contour reads.
const SECTIONS: usize = 16;
/// How far under the top of the part its top face is read, mm.
const UNDER_TOP: f64 = 0.01;
/// How near a wall a click on it stands, mm.
const ON_WALL: f64 = 0.02;
/// How much of a room is rounding, mm.
const ROOM_TOL: f64 = 1e-6;

/// One opening through the part.
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    /// Its wall.
    rim: Loop,
    /// The free area: inside the wall, without an island that stands in it.
    free: Region,
}

/// What a part shows from above in one setup.
#[derive(Clone, Debug)]
pub struct PartShape {
    pub entity: String,
    /// The height of its top.
    pub top: f64,
    openings: Vec<Opening>,
    silhouette: Region,
    /// The closed loops inside its top face.
    top_holes: Vec<Region>,
}

/// A place for a start hole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub at: [f64; 2],
    /// The diameter of the modeled round hole that it is the centre of.
    pub round: Option<f64>,
    /// The distance from the place to the nearest wall, mm.
    pub room: f64,
}

/// The width of the kerf on a contour of `setup`, mm: the wire and a spark
/// gap on each side, the widest of the conditions that the wire of the setup
/// can burn with.
#[must_use]
pub fn kerf_width(world: &World, setup: Option<&str>) -> f64 {
    let sound = |d: &f64| d.is_finite() && *d > 0.0;
    let own = setup_wire::contours(world, setup).iter().filter_map(|(_, tool, _)| setup_wire::diameter(world, tool)).filter(sound).reduce(f64::max);
    let edm = crate::machine::of_setup(world, setup).1.and_then(|m| m.edm);
    let widest = own.or_else(|| edm.as_ref().and_then(|e| e.wire_diameters.iter().copied().filter(sound).reduce(f64::max)));
    let conditions = edm.map(|e| e.conditions).unwrap_or_default();
    conditions
        .iter()
        .filter(|c| own.zip(c.wire_diameter).is_none_or(|(o, d)| (o - d).abs() <= WIRE_MATCH_MM))
        .filter_map(|c| Some(own.or(c.wire_diameter).or(widest)? + 2.0 * c.gap?))
        .filter(sound)
        .reduce(f64::max)
        .unwrap_or_else(|| widest.unwrap_or(SPARE_WIRE) + 2.0 * SPARE_GAP)
}

fn inside(outer: &Region, l: &Loop) -> bool {
    l.points().iter().all(|p| outer.contains(*p))
}

/// The openings of a silhouette, each with the islands that stand in it.
fn openings_of(silhouette: &Region) -> Result<Vec<Opening>, String> {
    let said = |e: crate::geo2d::GeoError| e.to_string();
    let mut out = Vec::new();
    for rim in silhouette.loops().iter().filter(|l| l.area() < 0.0) {
        let hole = Region::new(vec![rim.clone()]).map_err(said)?;
        let mut loops = vec![rim.clone()];
        loops.extend(silhouette.loops().iter().filter(|l| l.area() > 0.0 && inside(&hole, l)).cloned());
        out.push(Opening { rim: rim.clone(), free: Region::new(loops).map_err(said)? });
    }
    Ok(out)
}

/// The part `entity` as `setup` holds it, seen from above.
///
/// # Errors
/// Why its walls cannot be read, with its name.
pub fn shape(world: &World, setup: Option<&str>, entity: &str) -> Result<PartShape, String> {
    let why = |e: String| format!("the openings of '{entity}' cannot be read: {e}");
    let e = model::find_by_name(world, entity).ok_or_else(|| why("it is gone".into()))?;
    let facets = setup_align::facets_in(world, &e, setup).filter(|f| !f.is_empty()).ok_or_else(|| why("it has no geometry".into()))?;
    let silhouette = slice::project(&facets, SECTIONS).map_err(|e| why(e.to_string()))?;
    let top = facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
    let openings = openings_of(&silhouette).map_err(why)?;
    // The top face only helps a click over a broken edge: no face, no help.
    let face = slice::slice(&facets, top - UNDER_TOP).unwrap_or_default();
    let top_holes = face.loops().iter().filter(|l| l.area() < 0.0).filter_map(|l| Region::new(vec![l.clone()]).ok()).collect();
    Ok(PartShape { entity: entity.to_owned(), top, openings, silhouette, top_holes })
}

impl PartShape {
    /// The opening whose free area holds `xy`; else, for a point over a
    /// broken edge, the one opening inside the loop of the top face there.
    #[must_use]
    pub fn under(&self, xy: [f64; 2]) -> Option<&Opening> {
        let p = Point2::new(xy[0], xy[1]);
        self.openings.iter().find(|o| o.free.contains(p)).or_else(|| {
            let hole = self.top_holes.iter().find(|h| h.contains(p))?;
            let mut in_it = self.openings.iter().filter(|o| inside(hole, &o.rim));
            in_it.next().filter(|_| in_it.next().is_none())
        })
    }

    /// The opening whose wall `xy` stands on.
    #[must_use]
    pub fn at_wall(&self, xy: [f64; 2]) -> Option<&Opening> {
        let p = Point2::new(xy[0], xy[1]);
        self.openings
            .iter()
            .map(|o| (o.free.wall_distance(p), o))
            .filter(|(d, _)| *d <= ON_WALL)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, o)| o)
    }

    /// The distance from `at` to the nearest wall of the part, mm.
    #[must_use]
    pub fn room(&self, at: [f64; 2]) -> f64 {
        self.silhouette.wall_distance(Point2::new(at[0], at[1]))
    }
}

/// The centroid of a ring's area.
fn middle(rim: &Loop) -> Option<Point2> {
    let pts = rim.points();
    let o = *pts.first()?;
    let (mut a, mut x, mut y) = (0.0, 0.0, 0.0);
    for (i, p) in pts.iter().enumerate() {
        let q = pts.get(i + 1).unwrap_or(&o);
        let (px, py, qx, qy) = (p.x - o.x, p.y - o.y, q.x - o.x, q.y - o.y);
        let c = px * qy - qx * py;
        a += c;
        x += (px + qx) * c;
        y += (py + qy) * c;
    }
    let at = Point2::new(o.x + x / (3.0 * a), o.y + y / (3.0 * a));
    (at.x.is_finite() && at.y.is_finite()).then_some(at)
}

/// The holes that recognition finds in `entity`, as centre and diameter.
fn round_holes(world: &World, setup: Option<&str>, entity: &str) -> Vec<([f64; 2], f64)> {
    let holes = operation::holes_of(world, setup, &SrcRef::Entity(entity.to_owned())).unwrap_or_default();
    holes.iter().map(|h| ([h.xy.x, h.xy.y], 2.0 * h.radius)).filter(|(_, d)| d.is_finite() && *d > 0.0).collect()
}

/// Why a start hole of `diameter` cannot stand in the centre of a modeled
/// round hole `round` wide. A small round hole is the start hole itself.
fn round_refusal(round: f64, diameter: f64, kerf: f64) -> Option<String> {
    if diameter > round + ROOM_TOL {
        return Some(format!("a start hole of \u{d8} {diameter:.3} mm does not fit in the modeled hole of \u{d8} {round:.3} mm"));
    }
    (round <= kerf).then(|| format!("the modeled hole of \u{d8} {round:.3} mm is too small for the wire: its kerf is {kerf:.3} mm wide"))
}

/// Whether each point of `rim` stands on the circle `d` wide round `c`.
fn is_circle(rim: &Loop, c: [f64; 2], d: f64) -> bool {
    let tol = (0.01 * d).max(0.02);
    rim.points().iter().all(|p| ((p.x - c[0]).hypot(p.y - c[1]) - 0.5 * d).abs() <= tol)
}

/// The place of a start hole of `diameter` in `opening` of `part`.
///
/// # Errors
/// The hole does not fit: both diameters.
pub fn place(world: &World, setup: Option<&str>, part: &PartShape, opening: &Opening, diameter: f64) -> Result<Place, String> {
    if let Some(why) = bad_diameter(diameter) {
        return Err(why);
    }
    let kerf = kerf_width(world, setup);
    if let Some((at, round)) = round_holes(world, setup, &part.entity).into_iter().find(|(c, d)| is_circle(&opening.rim, *c, *d)) {
        return match round_refusal(round, diameter, kerf) {
            None => Ok(Place { at, round: Some(round), room: 0.5 * round }),
            Some(why) => Err(why),
        };
    }
    let need = 0.5 * diameter + kerf;
    let fits = |p: Point2| Some(opening.free.wall_distance(p)).filter(|r| opening.free.contains(p) && *r + ROOM_TOL >= need);
    if let Some((p, room)) = middle(&opening.rim).and_then(|p| fits(p).map(|r| (p, r))) {
        return Ok(Place { at: [p.x, p.y], round: None, room });
    }
    let (p, room) = opening.free.most_room().map_err(|e| format!("no start hole fits in this opening: {e}"))?;
    if room + ROOM_TOL >= need {
        return Ok(Place { at: [p.x, p.y], round: None, room });
    }
    let most = 2.0 * (room - kerf);
    Err(if most > 0.0 {
        format!("a start hole of \u{d8} {diameter:.3} mm does not fit in this opening: clear of the {kerf:.3} mm kerf there is room for \u{d8} {most:.3} mm")
    } else {
        format!(
            "a start hole of \u{d8} {diameter:.3} mm does not fit in this opening: it is \u{d8} {:.3} mm wide where it is widest, and the kerf takes {kerf:.3} mm on each side",
            2.0 * room
        )
    })
}

/// Why `diameter` is no diameter of a start hole.
#[must_use]
pub fn bad_diameter(diameter: f64) -> Option<String> {
    let ok = diameter.is_finite() && diameter > 0.0 && diameter <= MAX_START_HOLE_MM;
    (!ok).then(|| format!("a start hole of \u{d8} {diameter} mm is no hole for a wire (more than 0, at most {MAX_START_HOLE_MM} mm)"))
}

/// Why a start hole of `diameter` cannot stand at `at` in `setup`: it cuts a
/// finished wall of a part, or the kerf that the wire takes along it. `None`
/// when it is clear of each wall.
#[must_use]
pub fn refusal(world: &World, setup: Option<&str>, at: [f64; 2], diameter: f64) -> Option<String> {
    if let Some(why) = bad_diameter(diameter) {
        return Some(why);
    }
    let kerf = kerf_width(world, setup);
    let need = 0.5 * diameter + kerf;
    for (name, _) in model::model_entities(world).into_iter().filter(|(_, e)| setup_align::is_part(world, e)) {
        let part = match shape(world, setup, &name) {
            Ok(p) => p,
            Err(why) => return Some(why),
        };
        let room = part.room(at);
        if room + ROOM_TOL >= need {
            continue;
        }
        let round = round_holes(world, setup, &name).into_iter().find(|(c, _)| (c[0] - at[0]).hypot(c[1] - at[1]) <= SAME_HOLE);
        match round.map(|(_, d)| round_refusal(d, diameter, kerf)) {
            Some(None) => {}
            Some(why) => return why,
            None => {
                return Some(format!(
                    "a start hole of \u{d8} {diameter:.3} mm at X {:.3} Y {:.3} is too near the finished wall of '{name}': with the {kerf:.3} mm kerf it needs {need:.3} mm, and there is {room:.3} mm",
                    at[0], at[1]
                ));
            }
        }
    }
    None
}
