//! The stock that a setup stands on, as shape and place in the setup's own frame
//! (#8305): its own, or the block that it takes over. The setup keeps an own copy
//! while it takes over, and that copy does not follow the source: nothing that
//! decides a depth, a zero or a cut may read it.
//! Provenance: our own design over `setup_stock`.

use std::cell::Cell;

use flecs_ecs::prelude::{Entity, World};

use crate::schema::Location;
use crate::setup_stock::{carried_origin_stock, uses_carried_stock};
use crate::stock::StockShape;
use crate::{model, setup, setup_align};

thread_local! {
    /// The post gate reads the program a second time with the old copies.
    static OLD_COPIES: Cell<bool> = const { Cell::new(false) };
}

/// Run `f` with [`standing`] and [`facets`] on the own copy of each setup that
/// takes over a block, as the checks read it before the block of the source was
/// read. The gate does this beside its first reading: a program must pass both.
pub(crate) fn with_old_copies<R>(f: impl FnOnce() -> R) -> R {
    /// Puts the flag back also when `f` unwinds.
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            let _ = OLD_COPIES.try_with(|o| o.set(self.0));
        }
    }
    let _back = Back(OLD_COPIES.replace(true));
    f()
}

/// Does a setup of the document keep a copy that is not the block it stands on?
pub(crate) fn any_old_copy(world: &World) -> bool {
    setup::names(world).iter().any(|n| {
        let shape = |e: Option<Entity>| e.and_then(|e| model::stock_def_of(world, &e));
        let copy = shape(setup::stock_entity(world, Some(n)));
        copy_is_old(world, Some(n)) || (uses_carried_stock(world, Some(n)) && copy.is_some() && standing(world, Some(n)).is_some_and(|s| Some(s.shape) != copy))
    })
}

/// The facets of the block that `setup` stands on, in its frame.
pub(crate) fn facets(world: &World, setup: Option<&str>) -> Option<Vec<crate::geometry::Triangle>> {
    if OLD_COPIES.get() {
        return model::world_facets(world, &setup::stock_entity(world, setup)?);
    }
    crate::setup_stock::effective_stock_facets(world, setup)
}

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
    if OLD_COPIES.get() || !uses_carried_stock(world, setup) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{ActivateSetup, CreateSetup, History, SetSetupStockSource, SetStock};
    use crate::setup_stock::StockSource;

    fn high(world: &World) -> f64 {
        match standing(world, Some("Setup2")).map(|s| s.shape) {
            Some(StockShape::Box { dz, .. }) => dz,
            other => panic!("a box, got {other:?}"),
        }
    }

    /// Setup2 took its copy at 20 mm; the block of Setup1 is 10 mm now.
    #[test]
    fn the_second_reading_sees_the_copy_and_ends_with_it() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let block = |dz: f64| StockShape::Box { dx: 60.0, dy: 60.0, dz };
        h.execute(&world, SetStock::new(&world, block(20.0), Location::default()).expect("stock"));
        h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
        h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("takes it over"));
        assert!(!any_old_copy(&world), "the copy is the block");
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, block(10.0), Location::default()).expect("10 high"));
        assert!(any_old_copy(&world));
        assert_eq!((high(&world), with_old_copies(|| high(&world)), high(&world)), (10.0, 20.0, 10.0));
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| with_old_copies(|| panic!("a check failed"))));
        assert!(caught.is_err());
        assert_eq!(high(&world), 10.0, "the flag goes back when a check panics");
        // The two readers that take the larger one.
        let r = crate::stock_turn::turn_radius_for(&world, Some("Setup2"), [0.0, 0.0]).expect("a radius");
        assert!((r - 30.0_f64.hypot(30.0)).abs() < 1e-9);
    }
}
