//! A sheet between closed bodies (#9414, #9433). A body with two sides and a gap
//! has two facets on each edge of the gap. Where closed bodies stand against that
//! edge, the count of its facets is even and they are on different sides, so
//! the edge alone shows no gap (`open_edge`).
//!
//! Two laws, asked at places on each facet:
//!
//! - **A facet of a closed body has the solid on one side, so no way leaves from
//!   that side without a crossing**, with one leg or with two ([`Mesh::leaves`]).
//!   A facet with a free way to the outside from each of its two sides has no
//!   solid behind it.
//! - **On a line through closed bodies, each facet is one end of a piece of
//!   solid, and the other end is at a different place.** So the facets at one
//!   place are never more than all the others on that line ([`too_many_here`]).
//!   This shows a sheet that lies directly on a closed body.
//!
//! Each doubt counts as a crossing, or as a line that says nothing. So a mesh of
//! closed bodies is not called open, with one exception: at a place where a body
//! is not thicker than the tolerance, its two walls are the two sides of a sheet.
//!
//! Provenance: the crossing of a ray with a closed surface (Jordan-Brouwer
//! separation; textbook point-in-polyhedron test, O'Rourke, "Computational
//! Geometry in C", 1998, ch. 7). Our own code, no vendor material.

use std::collections::HashSet;
use std::sync::Arc;

use super::open_edge::{Key, is_needle, key};
use crate::geometry::{Point3, Triangle};
use crate::pick::ray_index;

/// The least part of a way that goes square away from the facet. A way that is
/// flatter runs along the facet, and it shows nothing.
const AWAY: f64 = 0.2;

/// The area of a facet for each place that is asked on it, in mm2. The places
/// are some 5 mm apart, so the part under a gap for a small tool gets one.
const AREA_OF_A_PLACE: f64 = 12.0;

/// A facet with no side longer than this is asked at one place only, in mm: the
/// places of its neighbours are close enough.
const SMALL: f64 = 4.0;

/// The most parts of one side of a facet: the time for one facet has a limit.
const MOST_PARTS: f64 = 32.0;

/// Two facets with an angle below this between them are parallel (a sine). The
/// rounding of an STL turns a facet of 1 mm by less.
const PARALLEL: f64 = 1e-4;

/// A place on a facet of `tris` that is a sheet. The facets are read from the
/// lowest middle on, so the answer does not change from run to run.
pub(super) fn free_on_both_sides(tris: Vec<Triangle>, tol: f64) -> Option<Point3> {
    let tris: Arc<[Triangle]> = tris.into();
    // Equal facets, and the two sides of one facet, have the same places.
    let mut seen: HashSet<[Key; 3]> = HashSet::new();
    let mut new = |t: &Triangle| {
        let mut corners = [t.a, t.b, t.c].map(key);
        corners.sort_unstable();
        seen.insert(corners)
    };
    let mut from: Vec<(Point3, Point3, &Triangle)> = tris
        .iter()
        .filter(|t| !is_needle(t, tol) && new(t))
        .map(|t| (at_part(t, 1.0 / 3.0, 1.0 / 3.0), t.normal(), t))
        .filter(|(_, n, _)| n.dot(*n) > 0.0)
        .collect();
    from.sort_by(|(a, ..), (b, ..)| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)).then(a.z.total_cmp(&b.z)));
    let size = tris.iter().flat_map(|t| [t.a, t.b, t.c]).fold(0.0_f64, |m, p| m.max(p.x.abs()).max(p.y.abs()).max(p.z.abs()));
    let mesh = Mesh { tris: Arc::clone(&tris), out: 4.0 * size + 1.0, tol };
    from.iter().find_map(|(_, n, t)| places(t).into_iter().find(|o| mesh.is_sheet(*o, *n)))
}

/// The point of `t` at the part `u` of the way to `b` and `v` of the way to `c`.
fn at_part(t: &Triangle, u: f64, v: f64) -> Point3 {
    let mix = |a: f64, b: f64, c: f64| a + (b - a) * u + (c - a) * v;
    Point3::new(mix(t.a.x, t.b.x, t.c.x), mix(t.a.y, t.b.y, t.c.y), mix(t.a.z, t.b.z, t.c.z))
}

/// The places to ask on `t`: one close to its middle, and the middles of equal
/// parts of it. The exact middle can lie on the other diagonal of an equal wall
/// behind it, and a line through an edge says nothing.
fn places(t: &Triangle) -> Vec<Point3> {
    let mut out = vec![at_part(t, 0.27, 0.40)];
    let [e, f, g] = [t.b - t.a, t.c - t.a, t.c - t.b];
    if [e, f, g].iter().all(|v| v.dot(*v) <= SMALL * SMALL) {
        return out;
    }
    let across = e.cross(f);
    let area = 0.5 * across.dot(across).sqrt();
    let parts = (area / AREA_OF_A_PLACE).sqrt().ceil().clamp(2.0, MOST_PARTS);
    let n = parts as usize;
    let part = |k: usize, thirds: f64| (k as f64 + thirds / 3.0) / parts;
    for i in 0..n {
        for j in 0..n - i {
            out.push(at_part(t, part(i, 1.0), part(j, 1.0)));
            if i + j + 1 < n {
                out.push(at_part(t, part(i, 2.0), part(j, 2.0)));
            }
        }
    }
    out
}

/// The point at the distance `k` along `d` from `o`.
fn along(o: Point3, d: Point3, k: f64) -> Point3 {
    Point3::new(o.x + d.x * k, o.y + d.y * k, o.z + d.z * k)
}

/// The six axes.
fn axes() -> impl Iterator<Item = Point3> {
    [1.0, -1.0].into_iter().flat_map(|v| [Point3::new(0.0, 0.0, v), Point3::new(v, 0.0, 0.0), Point3::new(0.0, v, 0.0)])
}

struct Mesh {
    tris: Arc<[Triangle]>,
    /// A length that goes from each place of the mesh to the outside.
    out: f64,
    tol: f64,
}

impl Mesh {
    /// Is the facet with the unit normal `n` a sheet at its place `o`?
    fn is_sheet(&self, o: Point3, n: Point3) -> bool {
        let tol = self.tol;
        let line: Vec<(Meet, &Triangle)> = ray_index::facets_near(&self.tris, along(o, n, -self.out), n, 2.0 * tol)
            .filter_map(|(_, t)| meet(t, o, n, tol).map(|m| (m, t)))
            .collect();
        // One facet alone is no sheet: each edge of the mesh has an even count,
        // so a loop through this one facet crosses the mesh at one more place.
        let is_here = |m: &Meet| if m.near { m.lo <= tol && m.hi >= -tol } else { m.at.abs() <= tol };
        if line.iter().filter(|(m, _)| is_here(m)).count() < 2 {
            return false;
        }
        too_many_here(&line, tol) || [1.0, -1.0].iter().all(|s| self.leaves(o, n, *s))
    }

    /// Does a way from `o` leave the mesh on the side `s` of the facet with the
    /// normal `n`? The straight ways are the normal, the six axes, and four flat
    /// ways. The ways with two legs go half of the free distance along the normal,
    /// and then along the facet or an axis: for a sheet close to a wide body.
    fn leaves(&self, o: Point3, n: Point3, s: f64) -> bool {
        let (u, w) = square_to(n);
        let up = along(Point3::ZERO, n, s);
        let flat = [(u, 1.0), (u, -1.0), (w, 1.0), (w, -1.0)]
            .map(|(e, v)| along(along(Point3::ZERO, up, 0.25), e, v * (1.0_f64 - 0.25 * 0.25).sqrt()));
        let Some(free) = self.first(o, up, Some(n), self.tol) else { return true };
        let mut straight = axes().chain(flat).filter(|d| d.dot(up) >= AWAY);
        if straight.any(|d| self.first(o, d, Some(n), self.tol).is_none()) {
            return true;
        }
        // A facet closer than this is at the start: `too_many_here` reads it.
        if free <= self.tol {
            return false;
        }
        // The second leg is clear of the facet at each end of the first. The corners
        // are on one point each, so a closed body has no gap for a thinner way.
        let tol = self.tol.min(0.25 * free);
        let turn = along(o, up, 0.5 * free);
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let around = [(1.0, 0.0), (half, half), (0.0, 1.0), (-half, half), (-1.0, 0.0), (-half, -half), (0.0, -1.0), (half, -half)]
            .map(|(a, b)| along(along(Point3::ZERO, u, a), w, b));
        around.into_iter().chain(axes()).any(|d| self.first(turn, d, None, tol).is_none())
    }

    /// The distance from `o` along `d` that has no crossing; `None` if the way
    /// leaves the mesh. With `start`, the normal of the facet that `o` is on, a
    /// facet in that plane is the start itself or its other side: the way leaves
    /// that plane at once. Without it, `o` is on no facet. A facet within `tol` of
    /// the way is a crossing.
    fn first(&self, o: Point3, d: Point3, start: Option<Point3>, tol: f64) -> Option<f64> {
        let in_start = |t: &Triangle| start.is_some_and(|n| [t.a, t.b, t.c].iter().all(|p| (*p - o).dot(n).abs() <= self.tol));
        ray_index::facets_near(&self.tris, o, d, 2.0 * tol)
            .filter(|(_, t)| !in_start(t))
            .filter_map(|(_, t)| meet(t, o, d, tol))
            .filter(|m| m.at > 0.0 || (start.is_none() && m.near && m.hi > 0.0))
            .map(|m| if m.near { m.lo.max(0.0) } else { m.at })
            .reduce(f64::min)
    }
}

/// Are more facets at the start of `line` than at all other places of it? A line
/// in doubt says nothing: it passes an edge, its count is odd, or two facets at
/// the start are not parallel (the sharp edge of a body).
fn too_many_here(line: &[(Meet, &Triangle)], tol: f64) -> bool {
    if line.len() % 2 == 1 || line.iter().any(|(m, _)| m.near) {
        return false;
    }
    // The rounding can put all the facets at the start a little behind it.
    line.iter().filter(|(low, _)| low.at.abs() <= tol).any(|(low, first)| {
        let here = || line.iter().filter(|(m, _)| m.at >= low.at && m.at - low.at <= tol);
        let n = first.normal();
        let parallel = |t: &Triangle| {
            let off = n.cross(t.normal());
            off.dot(off) <= PARALLEL * PARALLEL
        };
        2 * here().count() > line.len() && here().all(|(_, t)| parallel(t))
    })
}

/// Two unit vectors square to the unit vector `d` and to each other.
fn square_to(d: Point3) -> (Point3, Point3) {
    let flat = if d.x.abs() < 0.6 { Point3::new(1.0, 0.0, 0.0) } else { Point3::new(0.0, 1.0, 0.0) };
    let u = d.cross(flat);
    let len = u.dot(u).sqrt();
    let u = Point3::new(u.x / len, u.y / len, u.z / len);
    (u, d.cross(u))
}

/// Where a line meets a facet, as distances along the line.
struct Meet {
    at: f64,
    /// The first and the last corner of the facet.
    lo: f64,
    hi: f64,
    /// The line passes within the tolerance of a side of the facet.
    near: bool,
}

/// Does the line through `o` along the unit vector `d` cross `t`, or pass it
/// within `tol`?
fn meet(t: &Triangle, o: Point3, d: Point3, tol: f64) -> Option<Meet> {
    let v = [t.a - o, t.b - o, t.c - o];
    // Seen along the line: the line is the point 0, 0.
    let (u, w) = square_to(d);
    let near = holds_zero(v.map(|q| (q.dot(u), q.dot(w))), tol)?;
    // The place on the line, kept between the corners: a steep facet that the
    // line passes beside has its plane far off.
    let ends = v.map(|q| q.dot(d));
    let (lo, hi) = ends.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), a| (lo.min(*a), hi.max(*a)));
    let plane = (v[1] - v[0]).cross(v[2] - v[0]);
    let at = plane.dot(v[0]) / plane.dot(d);
    let at = if at.is_finite() { at.max(lo).min(hi) } else { hi };
    Some(Meet { at, lo, hi, near })
}

/// Is the point 0, 0 in the triangle `p`, or within `tol` of it? The answer says
/// if it is within `tol` of a side.
fn holds_zero(p: [(f64, f64); 3], tol: f64) -> Option<bool> {
    let sides = [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])];
    let turn = sides.map(|(a, b)| a.0 * b.1 - a.1 * b.0);
    let within = turn.iter().all(|c| *c >= 0.0) || turn.iter().all(|c| *c <= 0.0);
    // A triangle seen on its edge has no inside: only its sides count.
    let near = sides.iter().any(|(a, b)| {
        let e = (b.0 - a.0, b.1 - a.1);
        let len2 = e.0 * e.0 + e.1 * e.1;
        let k = if len2 > 0.0 { (-(a.0 * e.0 + a.1 * e.1) / len2).clamp(0.0, 1.0) } else { 0.0 };
        let off = (a.0 + e.0 * k, a.1 + e.1 * k);
        off.0 * off.0 + off.1 * off.1 <= tol * tol
    });
    let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
    (near || (within && area != 0.0)).then_some(near)
}

#[cfg(test)]
#[path = "sheet_tests.rs"]
mod tests;
