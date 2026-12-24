//! The top of the vise jaws of a setup, as a world Z (owner test, 22 Dec,
//! point 4): a Face page says at once when its cut reaches it.
//! Provenance: our own reading of this repo's built-in vise frame
//! (`vise::ViseParams`, floor at frame z 0, jaws `jaw_height` tall).

use flecs_ecs::prelude::World;

use crate::geometry::{Point3, transform_point};
use crate::{fixture, machine::Kind, model, part_in_spindle, posting, setup, setup_align, setup_stock, setup_wcs_flip};

/// The highest jaw top (world Z) of the built-in vises that hold the stock of
/// `setup`, `None` with no built-in vise. Read from each vise's frame: the
/// point `jaw_height` over its floor. A second vise beside the part does not
/// count, unless none of them stands round the stock.
#[must_use]
pub fn jaw_top_z(world: &World, setup: Option<&str>) -> Option<f64> {
    let tops: Vec<(bool, f64)> = fixture::tagged(world, setup)
        .iter()
        .filter_map(|(_, e)| {
            let vise = fixture::def_of(world, e)?.vise?;
            let pose = model::transform_of(world, e).unwrap_or_default();
            let top = transform_point(Point3::new(0.0, 0.0, vise.jaw_height), pose.pos, pose.rot).z;
            top.is_finite().then(|| (holds(world, setup, e), top))
        })
        .collect();
    let any = tops.iter().any(|(holds, _)| *holds);
    tops.into_iter().filter(|(holds, _)| *holds || !any).map(|(_, top)| top).reduce(f64::max)
}

/// Whether the vise `e` stands round the middle of the setup's stock, seen from
/// above. `false` with no stock to hold.
fn holds(world: &World, setup: Option<&str>, e: &flecs_ecs::prelude::Entity) -> bool {
    let (Some(stock), Some(steel)) = (setup_stock::effective_stock_aabb(world, setup), model::entity_world_aabb(world, e)) else { return false };
    let mid = |lo: f64, hi: f64| (lo + hi) * 0.5;
    let (x, y) = (mid(stock.min.x, stock.max.x), mid(stock.min.y, stock.max.y));
    (steel.min.x..=steel.max.x).contains(&x) && (steel.min.y..=steel.max.y).contains(&y)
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
    let cut = crate::operation::resolve_height(world, setup, Some(src), bottom)?;
    if !cut.is_finite() {
        return None;
    }
    let mut high = f64::NEG_INFINITY;
    let mut obstacle = "jaws";
    let mut other = Vec::new();
    let steel = fixture::tagged(world, setup);
    let held = steel.iter().any(|(_, e)| fixture::def_of(world, e).is_some_and(|f| f.vise.is_some()) && holds(world, setup, e));
    for (name, e) in steel {
        // A vise beside the part is an obstacle like another fixture.
        let vise = fixture::def_of(world, &e).and_then(|f| f.vise).filter(|_| !held || holds(world, setup, &e));
        let Some(vise) = vise else {
            // No tool sweep is available in the editor. Do not promise
            // that a fixed height clears another clamp or imported fixture.
            // The page asks in each frame, so a large scan is not measured.
            let small = model::facets_of(world, &e).is_some_and(|f| f.len() <= 20_000);
            let top = small.then(|| model::entity_world_aabb(world, &e)).flatten().map_or(f64::INFINITY, |b| b.max.z);
            other.push((name, if top.is_finite() { top } else { f64::INFINITY }));
            continue;
        };
        let pose = model::transform_of(world, &e).unwrap_or_default();
        let axis = transform_point(Point3::new(0.0, 0.0, 1.0), Point3::ZERO, pose.rot);
        if !axis.is_finite() || (axis.z - 1.0).abs() > 1e-12 {
            other.push((name, f64::INFINITY));
            continue;
        }
        let top = pose.pos.z + vise.jaw_height.max(vise.housing_height);
        if !top.is_finite() {
            other.push((name, f64::INFINITY));
        } else if top > high {
            high = top;
            obstacle = if vise.housing_height > vise.jaw_height { "housing" } else { "jaws" };
        }
    }
    // Parallels and other supports under the jaws stand below each Bottom
    // that the line can name: only what stands higher is in the way.
    let in_the_way: Vec<String> = other.into_iter().filter(|(_, top)| *top > high + 1e-6).map(|(name, _)| name).collect();
    if !in_the_way.is_empty() {
        return Some(format!("Check tool clearance at {} before setting Bottom.", in_the_way.join(", ")));
    }
    if cut > high + 1e-6 {
        return None;
    }
    let z = program_z(world, setup, high)?;
    let unit = crate::units::of(world);
    let at = crate::units::len(z, unit, 3);
    let bottom = crate::units::len(z + 0.5, unit, 3);
    let what = if obstacle == "housing" { "The vise housing reaches" } else { "The jaws reach" };
    Some(format!("{what} to Z {at}. Set Bottom to {bottom} {} or higher (fixed value).", unit.suffix()))
}
