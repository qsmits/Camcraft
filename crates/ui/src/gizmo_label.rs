//! #7015: the name drawn beside a work-offset triad. It is the offset
//! name of the post the owning setup posts with (`G54` on an ISO post,
//! `preset 1` on a Klartext post), read through the same call the
//! Browser, the status chip and the view cube caption use. A WCS no
//! setup owns gets a neutral word, never a guessed offset.
//!
//! Provenance: our own display rule; RS-274 / ISO 6983 work offset
//! selection, no vendor material consulted.

use camcraft_app::setup;
use flecs_ecs::prelude::World;

/// With the part as modelled, setup zero and model origin coincide.
pub(crate) const NOT_PLACED: &str = "model origin (not placed)";

pub(crate) fn unplaced(world: &World, ctx: Option<&str>) -> &'static str {
    if camcraft_app::setup_align::alignment(world, ctx).is_some() { "setup zero (not placed)" } else { NOT_PLACED }
}

/// The unplaced zero stays at (0, 0, 0) in the setup. Use the same cached
/// part bounds as the height controls, never the stock or vise. A bounding
/// box alone cannot tell whether there is metal at the origin.
pub(crate) fn turned_zero(world: &World, ctx: Option<&str>) -> Option<String> {
    use camcraft_app::setup_align;
    setup_align::alignment(world, ctx)?;
    let Some(b) = setup_align::part_aabb_in(world, ctx) else {
        return Some("at the setup origin (part size unknown)".into());
    };
    let mm = |v: f64| {
        let n = format!("{:.3}", v.abs());
        format!("{} mm", n.trim_end_matches('0').trim_end_matches('.'))
    };
    let eps = 0.0005;
    let height = if b.min.z.abs() < eps {
        "level with the underside".to_owned()
    } else if b.max.z.abs() < eps {
        "level with the top".to_owned()
    } else if b.min.z > 0.0 {
        format!("{} below the underside", mm(b.min.z))
    } else if b.max.z < 0.0 {
        format!("{} above the top", mm(b.max.z))
    } else {
        format!("{} above the underside", mm(b.min.z))
    };
    let mut where_at = vec![height];
    for (low, high, before, after) in [(b.min.x, b.max.x, "left of", "right of"), (b.min.y, b.max.y, "in front of", "behind")] {
        if low >= eps {
            where_at.push(format!("{} {before} the part", mm(low)));
        } else if high <= -eps {
            where_at.push(format!("{} {after} the part", mm(high)));
        }
    }
    if where_at.len() == 1 && b.min.z < -eps && b.max.z > eps {
        where_at.push(if b.min.x < -eps && b.max.x > eps && b.min.y < -eps && b.max.y > eps {
            "inside the part’s overall dimensions".to_owned()
        } else {
            "on the edge of the part’s outline box".to_owned()
        });
    }
    Some(where_at.join(", "))
}

/// The work offset of a setup by its name, and a warning while its zero
/// has no place: a name alone reads as a zero that somebody set. Words only: no
/// gate reads this.
pub(crate) fn offset_words(world: &World, ctx: Option<&str>) -> String {
    let name = setup::wcs_name(world, ctx);
    if setup::wcs_entity(world, ctx).is_some() { name } else { format!("{name} \u{b7} {}", unplaced(world, ctx)) }
}

/// The neutral label of a WCS entity that no setup claims.
pub(crate) const NEUTRAL: &str = "WCS";

/// The label of the work-coordinate entity `entity_name`: the offset name
/// of the setup that owns it, or of the setup-free document's own offset.
#[must_use]
pub(crate) fn of_wcs(world: &World, entity_name: &str) -> String {
    let setups = setup::names(world);
    if setups.is_empty() {
        return if setup::wcs_entity_name(world, None) == entity_name {
            setup::wcs_name(world, None)
        } else {
            NEUTRAL.to_owned()
        };
    }
    setups
        .iter()
        .find(|s| setup::wcs_entity_name(world, Some(s)) == entity_name)
        .map_or_else(|| NEUTRAL.to_owned(), |s| setup::wcs_name(world, Some(s)))
}
