//! A setup with a stock of its own (`seat_check`): it is judged by the law of a
//! carried one, against that stock as it is. The stock, the part or the steel
//! can change after the steel was placed.
//!
//! - A mill: all workholding. What cannot be judged is a warning.
//! - A shank holder: on each machine, and without a stock too. The part is
//!   bolted to it, so a gap or a tilt means that nothing holds the part.
//!
//! Provenance: our own design over `held_stock` and `shank_stock`.

use camcraft_sim::fixture_mesh::FixtureMesh;
use flecs_ecs::prelude::World;

use super::{Finding, Level, NOT_KNOWN, Scene, Steel, carriers, of_setup};
use crate::accessory::{Accessory, ShankHolder};
use crate::machine::Kind;
use crate::{fixture, model, part_in_spindle, setup};

/// The findings in setup `name`, which takes over no stock.
pub(super) fn judge(world: &World, name: &str, out: &mut Vec<Finding>) {
    let holders: Vec<String> = steel_in(world, name).into_iter().filter(|t| shank_of(t).is_some()).map(|t| t.name).collect();
    let all = part_in_spindle::work_kind(world, declared(name)) == Kind::Mill && setup::stock_entity(world, declared(name)).is_some();
    if !all && holders.is_empty() {
        return;
    }
    let mut found = Vec::new();
    of_setup(world, name.to_owned(), name.to_owned(), &mut found);
    for mut f in found {
        let holder = holders.contains(&f.fixture);
        if f.kind == NOT_KNOWN && !holder {
            f.level = Level::Unchecked;
        }
        if all || holder {
            out.push(f);
        }
    }
}

/// The fixtures of a setup, as they stand.
pub(super) fn steel_in(world: &World, name: &str) -> Vec<Steel> {
    let read = |(name, e): (String, flecs_ecs::prelude::Entity)| {
        let def = fixture::def_of(world, &e)?;
        let mesh = (carriers::carry(&def) == carriers::Carry::Unknown)
            .then(|| model::world_facets(world, &e).and_then(|f| FixtureMesh::build(&f).ok()))
            .flatten();
        Some(Steel { name, def, at: model::transform_of(world, &e).unwrap_or_default(), solid: model::entity_world_aabb(world, &e), mesh })
    };
    fixture::tagged(world, declared(name)).into_iter().filter_map(read).collect()
}

/// The chuck that `t` is.
pub(super) fn chuck_of(t: &Steel) -> Option<Accessory> {
    t.def.accessory.clone().filter(crate::accessory::chuck::is_chuck)
}

/// Is `t` a plate under the piece, with mod vise blocks on it?
pub(super) fn mod_vise(scene: &Scene, t: &Steel) -> bool {
    let blocks = |o: &Steel| o.def.mod_jaw.is_some() && o.def.plate.mount.as_ref().is_some_and(|m| m.plate == t.name);
    t.def.plate.plate.is_some() && scene.tagged.iter().any(blocks) && carriers::under_the_piece(scene, t)
}

/// Does a fixture that can carry stand under the piece?
pub(super) fn laid(scene: &Scene) -> bool {
    scene.tagged.iter().any(|t| carriers::carry(&t.def) != carriers::Carry::Never && carriers::under_the_piece(scene, t))
}

/// The setup of this name; the empty one stands for a document with none.
pub(super) fn declared(name: &str) -> Option<&str> {
    (!name.is_empty()).then_some(name)
}

/// The shank holder that `t` is: its shank's end carries the part, not its box.
pub(super) fn shank_of(t: &Steel) -> Option<&ShankHolder> {
    t.def.accessory.as_ref().and_then(crate::accessory::shank::of)
}
