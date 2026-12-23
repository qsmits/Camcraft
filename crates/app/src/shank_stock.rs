//! The stock over the end of a shank holder's shank: the machined one that a
//! setup takes over (`held_stock`), or the setup's own (a box, a round bar, a
//! model), read by the same question - which face lies on the shank?
//! Provenance: our own geometry; a triangle clipped to a square is the plain
//! Sutherland-Hodgman method (1974).

use flecs_ecs::prelude::World;

use crate::geometry::{Aabb, Point3, Triangle};
use crate::held_stock::{Held, Plan, Range};
use crate::{model, setup};

/// A stock that can lie on the end of a shank.
pub(crate) trait Over {
    /// The box of all its material.
    fn whole(&self) -> Result<Aabb, String>;
    /// The lowest face over a rectangle, or `None` when nothing is over it.
    fn lowest(&self, x: Range, y: Range) -> Option<f64>;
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

    fn said(&self) -> String {
        self.setup.as_ref().map_or_else(|| "the stock".into(), |s| format!("the stock of '{s}'"))
    }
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
