//! The stock over the end of a shank holder's shank: the machined one that a
//! setup takes over (`held_stock`), or the setup's own (a box, a round bar, a
//! model), read by the same question - which face lies on the shank?
//! Provenance: our own geometry; a triangle clipped to a square is the plain
//! Sutherland-Hodgman method (1974).

use flecs_ecs::prelude::World;

use crate::accessory::ShankHolder;
use crate::geometry::{Aabb, Point3, Triangle};
use crate::held_stock::{Held, Plan, Range, TOL};
use crate::{model, setup};

/// A stock that can lie on the end of a shank.
pub(crate) trait Over {
    /// The box of all its material.
    fn whole(&self) -> Result<Aabb, String>;
    /// The lowest face over a rectangle, or `None` when nothing is over it.
    fn lowest(&self, x: Range, y: Range) -> Option<f64>;
    /// Its lowest face over each point, where it stands over that point.
    fn bottoms(&self, at: &[(f64, f64)]) -> Vec<Option<f64>>;
    /// It, in words: "the stock that 'Setup1' leaves".
    fn said(&self) -> String;
}

impl Over for Held {
    fn whole(&self) -> Result<Aabb, String> {
        Held::whole(self)
    }

    fn lowest(&self, x: Range, y: Range) -> Option<f64> {
        self.heights(&Plan::WORLD, (x, y)).map(|z| z.0)
    }

    fn bottoms(&self, at: &[(f64, f64)]) -> Vec<Option<f64>> {
        at.iter().map(|&(x, y)| self.bottom_at(x, y)).collect()
    }

    fn said(&self) -> String {
        format!("the stock that '{}' leaves", self.from)
    }
}

/// The stock that a setup has of its own, as its mesh stands in the setup.
pub(crate) struct Own {
    setup: Option<String>,
    facets: Vec<Triangle>,
    pub(crate) all: Aabb,
}

impl Own {
    /// `None` when `declared` has no stock.
    pub(crate) fn of(world: &World, declared: Option<&str>) -> Option<Self> {
        let all = model::stock_world_aabb_for(world, declared)?;
        let facets = model::world_facets(world, &setup::stock_entity(world, declared)?)?;
        Some(Self { setup: setup::effective(world, declared), facets, all })
    }
}

impl Over for Own {
    fn whole(&self) -> Result<Aabb, String> {
        Ok(self.all)
    }

    fn lowest(&self, x: Range, y: Range) -> Option<f64> {
        self.facets.iter().filter_map(|t| lowest_in(t, x, y)).min_by(f64::total_cmp)
    }

    fn bottoms(&self, at: &[(f64, f64)]) -> Vec<Option<f64>> {
        let span = |v: &dyn Fn(&(f64, f64)) -> f64| at.iter().map(v).fold((f64::INFINITY, f64::NEG_INFINITY), |o: Range, v| (o.0.min(v), o.1.max(v)));
        let (x, y) = (span(&|p| p.0), span(&|p| p.1));
        let near = |t: &&Triangle| {
            let clear = |a: f64, b: f64, c: f64, r: Range| a.min(b).min(c) > r.1 || a.max(b).max(c) < r.0;
            !clear(t.a.x, t.b.x, t.c.x, x) && !clear(t.a.y, t.b.y, t.c.y, y)
        };
        let near: Vec<&Triangle> = self.facets.iter().filter(near).collect();
        at.iter().map(|&p| near.iter().filter_map(|t| z_over(t, p)).min_by(f64::total_cmp)).collect()
    }

    fn said(&self) -> String {
        self.setup.as_ref().map_or_else(|| "the stock".into(), |s| format!("the stock of '{s}'"))
    }
}

/// What the end of a shank touches when the stock comes down on it.
pub(crate) struct Contact {
    /// The height of the lowest face over the end.
    pub(crate) z: f64,
    /// How much of the end touches that face, 0 to 1.
    pub(crate) share: f64,
    /// Does the axis stand under what touches, or between it (a bolt hole over
    /// the axis)? If not, the part tips off the end and no bolt meets it.
    pub(crate) carries: bool,
}

/// How many points of the round end are read, and in how many directions the
/// axis is looked at.
const POINTS: u32 = 400;
const DIRECTIONS: u32 = 64;

/// The contact of `stock` with the end of the shank of `h`, whose axis is at
/// `at` (its X and Y); `None` when nothing stands over the end.
pub(crate) fn contact(stock: &dyn Over, h: &ShankHolder, at: Point3) -> Option<Contact> {
    let r = 0.5 * h.shank_diameter;
    // The axis, then points that each stand for the same area (a sunflower).
    let golden = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
    let mut points = vec![(at.x, at.y)];
    points.extend((0..POINTS).map(|i| {
        let (s, c) = (f64::from(i) * golden).sin_cos();
        let d = r * ((f64::from(i) + 0.5) / f64::from(POINTS)).sqrt();
        (at.x + d * c, at.y + d * s)
    }));
    let bottoms = stock.bottoms(&points);
    // The square in the round end too: steel between the points is not missed.
    let q = r * std::f64::consts::FRAC_1_SQRT_2;
    let square = stock.lowest((at.x - q, at.x + q), (at.y - q, at.y + q));
    let z = bottoms.iter().copied().flatten().chain(square).min_by(f64::total_cmp)?;
    let touch: Vec<(f64, f64)> = points.iter().zip(&bottoms).filter(|(_, b)| b.is_some_and(|b| b - z <= TOL)).map(|(p, _)| (p.0 - at.x, p.1 - at.y)).collect();
    let carries = !touch.is_empty()
        && (0..DIRECTIONS).all(|k| {
            let (s, c) = (f64::from(k) * std::f64::consts::TAU / f64::from(DIRECTIONS)).sin_cos();
            touch.iter().any(|p| p.0 * c + p.1 * s >= -TOL)
        });
    #[allow(clippy::cast_precision_loss)] // at most POINTS + 1
    let share = touch.len() as f64 / points.len() as f64;
    Some(Contact { z, share, carries })
}

impl Contact {
    /// Does the whole end touch? Two in a hundred points can be the grid.
    pub(crate) fn full(&self) -> bool {
        self.share >= 0.98
    }

    /// How much of the end touches, in words.
    pub(crate) fn words(&self) -> &'static str {
        const STEPS: [(f64, &str); 6] =
            [(0.15, "a small part"), (0.29, "a quarter"), (0.42, "a third"), (0.58, "half"), (0.7, "two thirds"), (0.85, "three quarters")];
        STEPS.iter().find(|(to, _)| self.share < *to).map_or("most", |(_, w)| w)
    }
}

/// The height of `t` over a point, its edges included; `None` beside it.
fn z_over(t: &Triangle, (x, y): (f64, f64)) -> Option<f64> {
    let (u, v) = ((t.b.x - t.a.x, t.b.y - t.a.y), (t.c.x - t.a.x, t.c.y - t.a.y));
    let d = u.0 * v.1 - u.1 * v.0;
    if d.abs() < 1e-9 {
        return None;
    }
    let (px, py) = (x - t.a.x, y - t.a.y);
    let (b, c) = ((px * v.1 - py * v.0) / d, (u.0 * py - u.1 * px) / d);
    let z = t.a.z + b * (t.b.z - t.a.z) + c * (t.c.z - t.a.z);
    (b >= -1e-9 && c >= -1e-9 && b + c <= 1.0 + 1e-9 && z.is_finite()).then_some(z)
}

/// The lowest Z of the part of `t` over a rectangle. A wall, or a facet that
/// only touches its edge, has no area seen from above and lies on nothing.
fn lowest_in(t: &Triangle, x: Range, y: Range) -> Option<f64> {
    let mut poly: Vec<[f64; 3]> = [t.a, t.b, t.c].iter().map(|p| [p.x, p.y, p.z]).collect();
    if poly.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    // Inside: `side * (p[axis] - at) >= 0`.
    for (axis, at, side) in [(0, x.0, 1.0), (0, x.1, -1.0), (1, y.0, 1.0), (1, y.1, -1.0)] {
        let depth = |p: &[f64; 3]| side * (p[axis] - at);
        let mut out = Vec::with_capacity(poly.len() + 1);
        for (p, q) in poly.iter().zip(poly.iter().cycle().skip(1)) {
            let (dp, dq) = (depth(p), depth(q));
            if dp >= 0.0 {
                out.push(*p);
            }
            if (dp >= 0.0) != (dq >= 0.0) {
                let s = dp / (dp - dq);
                out.push([0, 1, 2].map(|k| p[k] + s * (q[k] - p[k])));
            }
        }
        poly = out;
    }
    let turns = poly.iter().zip(poly.iter().cycle().skip(1));
    let area: f64 = turns.map(|(p, q)| p[0] * q[1] - q[0] * p[1]).sum();
    if area.abs() <= 1e-6 {
        return None;
    }
    poly.iter().map(|p| p[2]).min_by(f64::total_cmp)
}
