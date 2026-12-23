//! A setup with a stock of its own (`seat_check`): it is judged by the law of a
//! carried one, against that stock as it is. The stock, the part or the steel
//! can change after the steel was placed.
//!
//! - A mill: all workholding. What cannot be judged is a warning. An imported
//!   fixture is named only when it has steel under the stock: a clamp beside it
//!   or on it does not carry the part.
//! - A shank holder: on each machine, and without a stock too. The part is
//!   bolted to it, so a gap or a tilt means that nothing holds the part.
//!
//! Provenance: our own design over `held_stock` and `shank_stock`.

use camcraft_sim::fixture_mesh::FixtureMesh;
use flecs_ecs::prelude::World;

use super::{Finding, Level, NOT_CHECKED, NOT_KNOWN, Scene, Steel, carriers, is_plain, of_setup};
use crate::accessory::{Accessory, ShankHolder};
use crate::geometry::Aabb;
use crate::stock_sim::{SCAN_WORK_BUDGET, ScanWork};
use crate::held_stock::{self, Held, TOL};
use crate::machine::Kind;
use crate::{fixture, model, part_in_spindle, setup};

/// The findings in setup `name`, which takes over no stock.
pub(super) fn judge(world: &World, name: &str, out: &mut Vec<Finding>) {
    let tagged = steel_in(world, name);
    let holders: Vec<String> = tagged.iter().filter(|t| shank_of(t).is_some()).map(|t| t.name.clone()).collect();
    let all = part_in_spindle::work_kind(world, declared(name)) == Kind::Mill && setup::stock_entity(world, declared(name)).is_some();
    if !all && holders.is_empty() {
        return;
    }
    let stock = model::stock_world_aabb_for(world, declared(name));
    let beside = |f: &Finding| {
        f.kind == NOT_CHECKED
            && tagged.iter().any(|t| t.name == f.fixture && is_plain(&t.def) && stock.is_some_and(|b| !steel_under(t, &b)))
    };
    let mut found = Vec::new();
    of_setup(world, name.to_owned(), name.to_owned(), &mut found);
    // The gate reads steel inside a stock that is taken over (`fixture_carried`).
    // Here it is read by the same scan, for each fixture that has no jaws: those
    // are judged side by side already.
    if all && let Ok(Some(held)) = held_stock::before_the_cut(world, name) {
        for t in tagged.iter().filter(|t| t.def.vise.is_none() && t.def.mod_jaw.is_none() && chuck_of(t).is_none()) {
            if found.iter().any(|f| f.level == Level::Hold && f.fixture == t.name) {
                continue;
            }
            if let Some(depth) = inside(world, &held, t, stock.as_ref()) {
                let what = format!("it stands {depth:.3} mm inside {}: move it, or change the stock", held.stock());
                found.push(super::finding(&t.name, name, name, Level::Hold, "fixture_in_the_stock", what));
            }
        }
    }
    for mut f in found {
        let holder = holders.contains(&f.fixture);
        if f.kind == NOT_KNOWN && !holder {
            f.level = Level::Unchecked;
        }
        if (all && !beside(&f)) || holder {
            out.push(f);
        }
    }
}

/// How deep fixture `t` stands in the stock, past a touch.
fn inside(world: &World, held: &Held, t: &Steel, stock: Option<&Aabb>) -> Option<f64> {
    let (a, b) = (t.solid?, stock?);
    let shared = |p: f64, q: f64, r: f64, s: f64| q.min(s) - p.max(r) > held.tol;
    // Most fixtures only touch the box of the stock: no scan.
    let near = shared(a.min.x, a.max.x, b.min.x, b.max.x) && shared(a.min.y, a.max.y, b.min.y, b.max.y) && shared(a.min.z, a.max.z, b.min.z, b.max.z);
    let e = near.then(|| model::find_by_name(world, &t.name)).flatten()?;
    let mut work = ScanWork::new(SCAN_WORK_BUDGET);
    crate::fixture_carried::fixture_depth(world, &t.name, &e, held.body(), &mut work).filter(|d| *d > held.tol)
}

/// Has an imported fixture steel under the underside of the box `b`? One that
/// cannot be read may have it.
fn steel_under(t: &Steel, b: &Aabb) -> bool {
    const STEPS: u32 = 48;
    let Some(s) = t.solid else { return false }; // no geometry: nothing lies on it
    let (x, y) = ((s.min.x.max(b.min.x), s.max.x.min(b.max.x)), (s.min.y.max(b.min.y), s.max.y.min(b.max.y)));
    if x.1 - x.0 <= TOL || y.1 - y.0 <= TOL || s.min.z >= b.min.z {
        return false;
    }
    let Some(mesh) = &t.mesh else { return true };
    let mut budget = crate::fixture_carried::MESH_VISIT_BUDGET;
    let at = |r: (f64, f64), i: u32| r.0 + (r.1 - r.0) * (f64::from(i) + 0.5) / f64::from(STEPS);
    (0..STEPS * STEPS).any(|k| {
        let line = mesh.steel_on_line(at(x, k % STEPS), at(y, k / STEPS), &mut budget);
        line.is_none_or(|steel| steel.iter().any(|z| z.1 <= b.min.z + TOL))
    })
}

/// The fixtures of a setup, as they stand.
pub(super) fn steel_in(world: &World, name: &str) -> Vec<Steel> {
    let read = |(name, e): (String, flecs_ecs::prelude::Entity)| {
        let def = fixture::def_of(world, &e)?;
        let mesh = (carriers::carry(&def) == carriers::Carry::Unknown)
            .then(|| model::world_facets(world, &e).and_then(|f| FixtureMesh::build(&f).ok()))
            .flatten();
        Some(Steel { name, def, at: model::transform_of(world, &e).unwrap_or_default(), solid: model::entity_world_aabb(world, &e), outline: super::outline_of(world, &e), mesh })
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
