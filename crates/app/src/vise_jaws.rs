//! The top of the jaws of a built-in vise, as a world Z: a vise row says how far
//! the stock stands over them.
//! Provenance: our own reading of this repo's built-in vise frame (`vise`,
//! `vise_grip::jaw_reach`).

use flecs_ecs::prelude::{Entity, World};

use crate::geometry::{Point3, transform_point};
use crate::{fixture, model, vise_grip};

/// The jaw top of the built-in vise `e`; `None` for each other fixture. The frame
/// of a grip-jaw vise stands on its ledge, so its jaws reach less far over it.
#[must_use]
pub fn top_of(world: &World, e: &Entity) -> Option<f64> {
    span_of(world, e).map(|(_, top)| top)
}

/// Where the jaws of the built-in vise `e` can hold: from its floor, or the ledge of
/// a grip jaw, to the jaw top, as world Z.
#[must_use]
pub fn span_of(world: &World, e: &Entity) -> Option<(f64, f64)> {
    let vise = fixture::def_of(world, e)?.vise?;
    let pose = model::transform_of(world, e).unwrap_or_default();
    let z = |up: f64| transform_point(Point3::new(0.0, 0.0, up), pose.pos, pose.rot).z;
    let (low, top) = (z(0.0), z(vise_grip::jaw_reach(&vise)));
    (low.is_finite() && top.is_finite()).then_some((low, top))
}
