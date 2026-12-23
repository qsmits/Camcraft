//! The stock that a setup stands on, as shape and place in the setup's own frame
//! (#8305): its own, or the block that it takes over. The setup keeps an own copy
//! while it takes over, and that copy does not follow the source: nothing that
//! decides a depth, a zero or a cut may read it.
//! Provenance: our own design over `setup_stock`.

use flecs_ecs::prelude::{Entity, World};

use crate::schema::Location;
use crate::setup_stock::{carried_origin_stock, uses_carried_stock};
use crate::stock::StockShape;
use crate::{model, setup, setup_align};

/// The uncut block of a setup.
pub struct Standing {
    /// The stock entity with the shape: of this setup, or of the source.
    pub entity: Entity,
    pub shape: StockShape,
    /// Its place in the frame of the setup that asked.
    pub at: Location,
}

/// The uncut block that `setup` stands on; `None` when it has none, or when the
/// carry from the setup before it is refused.
#[must_use]
pub fn standing(world: &World, setup: Option<&str>) -> Option<Standing> {
    let own = |s: Option<&str>| {
        let entity = setup::stock_entity(world, s)?;
        let shape = model::stock_def_of(world, &entity)?;
        Some(Standing { entity, shape, at: model::transform_of(world, &entity).unwrap_or_default() })
    };
    if !uses_carried_stock(world, setup) {
        return own(setup);
    }
    let (origin, _, turn) = carried_origin_stock(world, setup)?;
    let source = own(Some(&origin))?;
    let mut at = setup_align::compose(turn, source.at);
    // The turn leaves its last digits in the place: rounding at 1e-9 mm takes them out.
    let tidy = |v: f64| (v * 1e9).round() / 1e9 + 0.0;
    (at.pos.x, at.pos.y, at.pos.z) = (tidy(at.pos.x), tidy(at.pos.y), tidy(at.pos.z));
    Some(Standing { at, ..source })
}

/// Does `setup` take over a block that is not where its own old copy is? Then what
/// was generated from the copy is not right.
pub(crate) fn copy_is_old(world: &World, setup: Option<&str>) -> bool {
    let Some((_, now, _)) = uses_carried_stock(world, setup).then(|| carried_origin_stock(world, setup)).flatten() else { return false };
    let far = |a: crate::geometry::Point3, b: crate::geometry::Point3| (a.x - b.x).abs().max((a.y - b.y).abs()).max((a.z - b.z).abs()) > 1e-6;
    model::stock_world_aabb_for(world, setup).is_some_and(|old| far(old.min, now.min) || far(old.max, now.max))
}
