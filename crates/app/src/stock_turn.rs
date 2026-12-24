//! The stock's turning radius (#1666): the radius a setup's stock sweeps
//! when it turns about the spindle axis, the world Z line through the
//! work offset's origin. Provenance: our own; the largest distance of a
//! polyhedron from a line is at one of its vertices (distance to a line
//! is a convex function), from general geometry.
//!
//! The axis-aligned stock box says nothing about the shape inside it: a
//! round bar's radius is its box's half-width, a square bar's is half
//! its diagonal. The lathe posts read this radius (`StockTurnRadius`) for
//! the moves before and after G30, so a box stock's corners are known.

use flecs_ecs::prelude::World;


/// The largest distance of the stock mesh of `setup` from the world Z
/// line through `axis` (X, Y), in world mm. None when the setup has no
/// stock, the stock has no finite vertex, or `axis` is not finite.
#[must_use]
pub fn turn_radius_for(world: &World, setup: Option<&str>, axis: [f64; 2]) -> Option<f64> {
    if !(axis[0].is_finite() && axis[1].is_finite()) {
        return None;
    }
    let mut tris = crate::setup_stock::effective_stock_facets(world, setup)?;
    // The own copy of a setup that takes over a block counts too: the larger
    // radius is the stricter one.
    if crate::setup_stock::uses_carried_stock(world, setup) {
        tris.extend(crate::setup::stock_entity(world, setup).and_then(|e| crate::model::world_facets(world, &e)).unwrap_or_default());
    }
    let mut r: Option<f64> = None;
    for t in tris.iter() {
        for p in [t.a, t.b, t.c] {
            let d = (p.x - axis[0]).hypot(p.y - axis[1]);
            if d.is_finite() {
                r = Some(r.map_or(d, |m| m.max(d)));
            }
        }
    }
    r
}
