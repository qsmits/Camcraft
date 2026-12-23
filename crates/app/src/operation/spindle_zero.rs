//! The work zero that a lathe setup proposes (provisional, 23 Dec): on the
//! part's own axis, at its front face. The turning kinds refuse a part that
//! does not turn about the zero (`spindle_law`), so the first operation of a
//! setup at the model origin failed on most models.
//!
//! A proposal only. Nothing is placed, saved or posted until the user takes
//! it, and `spindle_law` judges the placed zero as it judges each other one.
//!
//! Provenance: our own design; the front face on the centreline is the usual
//! lathe zero of any turning handbook.

use flecs_ecs::prelude::World;

use super::spindle_law::{SPINDLE_TOL, spindle_reading};
use crate::geometry::Point3;
use crate::machine::Kind;
use crate::{model, setup, setup_align};

/// The proposed zero of the declared setup. `None` where its zero is placed,
/// its machine is no lathe, or its one part has no axis along Z that the
/// lathe can turn about.
#[must_use]
pub fn proposed_zero(world: &World, declared: Option<&str>) -> Option<Point3> {
    if setup::wcs_entity(world, declared).is_some() || crate::part_in_spindle::work_kind(world, declared) != Kind::Lathe {
        return None;
    }
    let mut parts = model::model_entities(world).into_iter().filter(|(_, e)| setup_align::is_part(world, e));
    let (_, part) = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let facets = setup_align::facets_in(world, &part, declared)?;
    let axis = crate::multiaxis::axis::fit_report(&facets).ok()?.axis;
    if axis.dir.z.is_nan() || axis.dir.z.abs() <= 1e-9 {
        return None;
    }
    let front = facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).filter(|z| z.is_finite()).reduce(f64::max)?;
    let along = (front - axis.origin.z) / axis.dir.z;
    // To 0.0001 mm: the fit's last digits are noise, and the law below judges
    // the rounded point.
    let round = |v: f64| (v * 1e4).round() / 1e4 + 0.0;
    let zero = Point3::new(round(axis.origin.x + axis.dir.x * along), round(axis.origin.y + axis.dir.y * along), round(front));
    let read = spindle_reading(&facets, [zero.x, zero.y, zero.z])?;
    (read.trusted && read.worst() <= SPINDLE_TOL).then_some(zero)
}
