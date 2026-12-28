//! A setup stock's workpiece material (#2015): read and land the
//! `StockMaterial` component on a setup's stock entity, and resolve the
//! material that picks a tool's cutting-data row for that setup - the
//! stock's, else the document's, else none (the `Unknown` row).
//!
//! The stock is the one place that states the material. A setup that takes over the stock of
//! an earlier setup reads it there each time ([`source_setup`]); a stock of its own keeps its
//! word for the day that the setup goes back to it. The material of the
//! document speaks for a project of before, and the first pick writes it on the stock.
//! A project of before in which such a setup ran another material keeps that for it until the
//! next pick (`SetupDef::own_material`), so it posts the same.
//!
//! Provenance: our own design; the read/land split follows
//! `stock_source_only` (#1094). Only `SetStockMaterial`, the project
//! loader and the stock's delete/undo land it.

use flecs_ecs::prelude::*;

use crate::model;
use crate::schema::StockMaterial;
use crate::tools::WorkMaterial;

/// The material the stock entity `e` states, if any.
#[must_use]
pub fn of_entity(world: &World, e: &Entity) -> Option<WorkMaterial> {
    e.entity_view(world).try_get::<&StockMaterial>(|m| m.0)
}

/// The material that the block of the declared setup states, if any: its own stock's, or that
/// of the stock that it takes over.
#[must_use]
pub fn of_setup(world: &World, setup: Option<&str>) -> Option<WorkMaterial> {
    let own = crate::setup::stock_entity_name(world, setup);
    model::find_by_name(world, &if keeps_its_own(world, setup) { own } else { block_of(world, setup) }).and_then(|e| of_entity(world, &e))
}

/// Does `setup` run its own material on a block that it takes over (`SetupDef::own_material`)?
#[must_use]
pub fn keeps_its_own(world: &World, setup: Option<&str>) -> bool {
    let e = crate::setup::effective(world, setup).and_then(|s| model::find_by_name(world, &s));
    e.is_some_and(|e| e.entity_view(world).try_get::<&crate::schema::SetupDef>(|d| d.own_material) == Some(true))
}

/// The name of the stock that `setup` works on: the one of [`source_setup`].
#[must_use]
pub fn block_of(world: &World, setup: Option<&str>) -> String {
    crate::setup::stock_entity_name(world, source_setup(world, setup).as_deref().or(setup))
}

/// What a build from before the one place reads for `setup`: the word of its own stock, else
/// the document's.
fn read_before(world: &World, setup: &str) -> Option<WorkMaterial> {
    crate::setup::stock_entity(world, Some(setup)).and_then(|e| of_entity(world, &e)).or_else(|| crate::cutting::material_of(world))
}

/// What the project file says of `setup`: `true` where it reads the material of the stock that it
/// takes over and an older build reads another one, `false` where it keeps its own.
#[must_use]
pub(crate) fn file_says(world: &World, setup: &str) -> Option<bool> {
    if keeps_its_own(world, Some(setup)) {
        return Some(false);
    }
    (in_force(world, Some(setup)) != read_before(world, setup)).then_some(true)
}

/// A project was opened. `said`: the setups of which the file says it ([`file_says`]). Another
/// one that ran another material than its block keeps it.
pub(crate) fn settle(world: &World, said: &[(String, bool)]) {
    for name in crate::setup::names(world) {
        let word = said.iter().find(|(n, _)| *n == name).map(|(_, reads_there)| *reads_there);
        if word == Some(false) || word.is_none() && file_says(world, &name) == Some(true) {
            set_own(world, &name, true);
        }
    }
}

pub(crate) fn set_own(world: &World, setup: &str, own: bool) {
    let Some(e) = model::find_by_name(world, setup) else { return };
    if let Some(def) = crate::setup::def_of(world, setup) {
        e.entity_view(world).set(crate::schema::SetupDef { own_material: own, ..def });
    }
}

/// The material in force for a setup's operations: its stock's, else
/// the document's. `None` reads the tools' `Unknown` rows.
#[must_use]
pub fn in_force(world: &World, setup: Option<&str>) -> Option<WorkMaterial> {
    of_setup(world, setup).or_else(|| crate::cutting::material_of(world))
}

/// [`in_force`] for each setup, read in one pass.
pub(crate) fn in_force_each(world: &World) -> Vec<(String, Option<WorkMaterial>)> {
    use crate::stock_sim::route;
    let (chain, document) = (route::picks(world), crate::cutting::material_of(world));
    let (mut stocks, mut words) = (vec![(String::new(), false); chain.len()], Vec::new());
    world.each_entity::<(&crate::schema::Name, &crate::schema::SetupDef)>(|_, (n, d)| {
        if let Some(i) = chain.iter().position(|(name, _)| *name == n.0) {
            stocks[i] = (d.stock.clone(), d.own_material);
        }
    });
    world.each_entity::<(&crate::schema::Name, &StockMaterial)>(|_, (n, m)| words.push((n.0.clone(), m.0)));
    let word = |stock: &str| words.iter().find(|(name, _)| name == stock).map(|(_, m)| *m);
    let blocks = route::block_setups(world, &chain);
    let of = |i: usize| word(&stocks[if stocks[i].1 { i } else { blocks[i] }].0).or(document);
    let each: Vec<_> = (0..chain.len()).map(of).collect();
    chain.into_iter().map(|(name, _)| name).zip(each).collect()
}

/// #8143: the material in force for a setup, in words for a read-only
/// line: the material and where it comes from ("Mild steel (stock of
/// Setup1)", "Brass (document)", or that none is stated).
#[must_use]
pub fn in_force_line(world: &World, setup: Option<&str>) -> String {
    if let Some(m) = of_setup(world, setup) {
        let block = source_setup(world, setup).filter(|_| !keeps_its_own(world, setup));
        let at = block.or_else(|| crate::setup::effective(world, setup)).map_or_else(String::new, |n| format!(" of {n}"));
        return format!("{} (stock{at})", m.label());
    }
    crate::cutting::material_of(world)
        .map_or_else(|| "Not stated".to_owned(), |m| format!("{} (document)", m.label()))
}

/// The setup whose stock `setup` works on: the block that the simulation of the program has
/// there (`stock_sim::route`). One block has one material.
#[must_use]
pub fn source_setup(world: &World, setup: Option<&str>) -> Option<String> {
    crate::setup::effective(world, setup).map(|name| crate::stock_sim::route::block_setup(world, &name))
}

/// Write (or, `None`, clear) the stock entity's material. A stock that
/// is gone is skipped (idempotent replay).
pub fn land_entity(world: &World, e: &Entity, m: Option<WorkMaterial>) {
    let view = e.entity_view(world);
    match m {
        Some(m) => {
            view.set(StockMaterial(m));
        }
        None => {
            view.remove(world.component::<StockMaterial>());
        }
    }
}

/// [`land_entity`] by the stock's name.
pub fn land(world: &World, stock_name: &str, m: Option<WorkMaterial>) {
    if let Some(e) = model::find_by_name(world, stock_name) {
        land_entity(world, &e, m);
    }
}
