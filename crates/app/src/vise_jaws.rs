//! The top of the vise jaws of a setup, as a world Z (owner test, 22 Dec,
//! point 4): a Face page says at once when its cut reaches it.
//! Provenance: our own reading of this repo's built-in vise frame
//! (`vise::ViseParams`, floor at frame z 0, jaws `jaw_height` tall).

use flecs_ecs::prelude::World;

use crate::geometry::{Point3, transform_point};
use crate::{fixture, machine::Kind, model, part_in_spindle, posting, setup, setup_align, setup_wcs_flip};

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

/// The program Z of the world Z `z_world` in the work offset of `setup`,
/// or `None` where no work offset may be claimed: the setup's WCS is
/// turned or flipped in Z, the setup holds the part in the spindle (each
/// operation then posts at its tool's table-station offset), or its work
/// is not judged as a mill's. With no WCS placed, the post writes the
/// origin as 0, and so does this.
#[must_use]
pub fn program_z(world: &World, setup: Option<&str>, z_world: f64) -> Option<f64> {
    let upright = setup::wcs_entity(world, setup)
        .and_then(|e| model::transform_of(world, &e))
        .is_none_or(|t| setup_align::is_identity_rot(t.rot));
    let flipped = setup_wcs_flip::of_setup(world, setup)[2];
    let in_spindle = part_in_spindle::active(world, setup);
    let mill = part_in_spindle::work_kind(world, setup) == Kind::Mill;
    let z = z_world - posting::wcs_context(world, setup).1[2];
    (upright && !flipped && !in_spindle && mill && z.is_finite()).then_some(z)
}

/// Advice in the same fixed-Z frame as the Bottom editor. The extra
/// half millimetre is a suggestion only. The post still checks every move.
#[must_use]
pub fn contour_advice(
    world: &World, setup: Option<&str>, src: &crate::operation::SrcRef, bottom: crate::operation::Height,
) -> Option<String> {
    let jaws = jaw_top_z(world, setup)?;
    // A tilted vise can have a corner higher than its centreline.
    for (_, e) in fixture::tagged(world, setup) {
        if fixture::def_of(world, &e).is_some_and(|f| f.vise.is_some()) {
            let pose = model::transform_of(world, &e).unwrap_or_default();
            let axis = transform_point(Point3::new(0.0, 0.0, 1.0), Point3::ZERO, pose.rot);
            if !axis.is_finite() || (axis.z - 1.0).abs() > 1e-12 {
                return None;
            }
        }
    }
    let cut = crate::operation::resolve_height(world, setup, Some(src), bottom)?;
    if !cut.is_finite() || cut > jaws + 1e-6 {
        return None;
    }
    let z = program_z(world, setup, jaws)?;
    let unit = crate::units::of(world);
    let at = crate::units::len(z, unit, 3);
    let bottom = crate::units::len(z + 0.5, unit, 3);
    Some(format!("The jaws reach to Z {at}. Set Bottom to {bottom} {} or higher (fixed value).", unit.suffix()))
}
