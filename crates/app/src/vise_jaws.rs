//! The top of the vise jaws of a setup, as a world Z (owner test, 22 Dec,
//! point 4): a Face page says at once when its cut reaches it.
//! Provenance: our own reading of this repo's built-in vise frame
//! (`vise::ViseParams`, floor at frame z 0, jaws `jaw_height` tall).

use flecs_ecs::prelude::World;

use crate::geometry::{Point3, transform_point};
use crate::{fixture, model};

/// The highest jaw top (world Z) of the built-in vises of `setup`, `None`
/// with no built-in vise. Read from each vise's frame: the point
/// `jaw_height` over its floor.
#[must_use]
pub fn jaw_top_z(world: &World, setup: Option<&str>) -> Option<f64> {
    fixture::tagged(world, setup)
        .iter()
        .filter_map(|(_, e)| {
            let vise = fixture::def_of(world, e)?.vise?;
            let pose = model::transform_of(world, e).unwrap_or_default();
            let top = transform_point(Point3::new(0.0, 0.0, vise.jaw_height), pose.pos, pose.rot).z;
            top.is_finite().then_some(top)
        })
        .reduce(f64::max)
}
