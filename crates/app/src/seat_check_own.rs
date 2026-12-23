//! A shank holder in a setup with a stock of its own (`seat_check`): the part
//! is bolted to the end of the shank, so a gap there means that nothing holds
//! it, whatever stock it is. The stock, the part or the holder can change
//! after the holder was placed. No other fixture is judged here.
//! Provenance: our own geometry over `shank_stock`.

use camcraft_sim::fixture_mesh::FixtureMesh;
use flecs_ecs::prelude::World;

use super::{Finding, Level, Scene, Steel, finding, other, shank_of};
use crate::held_stock::Held;
use crate::shank_stock::Own;
use crate::{fixture, model, setup};

/// The findings on the shank holders of `declared`, which takes over no stock.
pub(super) fn judge(world: &World, declared: Option<&str>, out: &mut Vec<Finding>) {
    let is_holder = |d: crate::schema::FixtureDef| d.accessory.as_ref().is_some_and(|a| crate::accessory::shank::of(a).is_some());
    if !fixture::tagged(world, declared).iter().any(|(_, e)| fixture::def_of(world, e).is_some_and(is_holder)) {
        return;
    }
    let tagged = steel_in(world, declared);
    let name = setup::effective(world, declared).unwrap_or_default();
    let Some(own) = Own::of(world, declared) else {
        let who = if name.is_empty() { "the document".to_owned() } else { format!("'{name}'") };
        for t in tagged.iter().filter(|t| shank_of(t).is_some()) {
            let what = format!("its seat cannot be judged: {who} has no stock");
            out.push(finding(&t.name, &name, &name, Level::Hold, "fixture_seat_not_known", what));
        }
        return;
    };
    let s = Scene { held: Held::own(name.clone(), own.all), all: own.all, tagged, setup: name };
    let lies_on = |t: &Steel| shank_of(t).is_some_and(|h| other::on_the_shank(&s, &own, t, h));
    // What else has the piece makes a holder beside it a spare one.
    let has_it = s.tagged.iter().any(|t| super::chuck_of(t).is_some() || super::mod_vise(&s, t) || lies_on(t))
        || super::laid(&s)
        || !super::vise_seat::judge_all(&s, true).1.is_empty();
    for t in &s.tagged {
        let Some(h) = shank_of(t) else { continue };
        if has_it && other::spare(&s, &own, t, h) {
            out.push(super::note(&s, t, other::SPARE_SHANK));
        } else {
            out.extend(other::stands(s.hold(&t.name), &own, t, h));
        }
    }
}

/// The fixtures of a setup, as they stand.
pub(super) fn steel_in(world: &World, declared: Option<&str>) -> Vec<Steel> {
    let read = |(name, e): (String, flecs_ecs::prelude::Entity)| {
        let def = fixture::def_of(world, &e)?;
        let mesh = (super::carriers::carry(&def) == super::carriers::Carry::Unknown)
            .then(|| model::world_facets(world, &e).and_then(|f| FixtureMesh::build(&f).ok()))
            .flatten();
        Some(Steel { name, def, at: model::transform_of(world, &e).unwrap_or_default(), solid: model::entity_world_aabb(world, &e), mesh })
    };
    fixture::tagged(world, declared).into_iter().filter_map(read).collect()
}
