//! #9632: the setups that run another material than the block that they work on. A project of
//! before can have one (`SetupDef::own_material`), and it posts the program that it had. So the
//! open, each post and the Issues card say it, until a pick gives both one material.
//!
//! A setup without a cut in the program is not named, and neither is one whose block has the
//! same material.
//!
//! Provenance: our own rule.

use flecs_ecs::prelude::{Entity, World};

use crate::posting::GateWarning;
use crate::stock_material::{in_force, keeps_its_own, source_setup};
use crate::stock_sim::{Cut, cut_of};
use crate::tools::WorkMaterial;
use crate::{model, setup};

/// The kind of the warning, as a client reads it.
pub const KEPT_STOCK_MATERIAL: &str = "kept_stock_material";

/// One such setup: its cutting operations in the order of the program, and the words.
struct Kept {
    ops: Vec<String>,
    words: String,
}

fn kept(world: &World) -> Vec<Kept> {
    let word = |m: Option<WorkMaterial>| m.map_or("no material", |m| m.label());
    let mut out = Vec::new();
    for name in setup::names(world).into_iter().filter(|name| keeps_its_own(world, Some(name))) {
        let Some(source) = source_setup(world, Some(&name)).filter(|source| *source != name) else { continue };
        let (its, block) = (in_force(world, Some(&name)), in_force(world, Some(&source)));
        if its == block {
            continue;
        }
        let cuts = |e: &Entity| model::operation_of(world, e).is_some_and(|op| !op.suppressed && setup::effective(world, op.setup.as_deref()).as_ref() == Some(&name) && cut_of(world, &op) == Cut::Counted);
        let ops: Vec<String> = setup::operation_order(world).into_iter().filter(|(_, e)| cuts(e)).map(|(op, _)| op).collect();
        if !ops.is_empty() {
            let words = format!(
                "setup '{name}' runs the speeds and feeds for {}, but the stock of '{source}' that it takes over is {} - \
                 pick the material on the stock page of '{name}': a pick gives both one material",
                word(its),
                word(block)
            );
            out.push(Kept { ops, words });
        }
    }
    out
}

/// One line for each such setup, for the open of a project.
#[must_use]
pub fn notes(world: &World) -> Vec<String> {
    texts(world, None)
}

/// One warning for each such setup, on its first cut.
#[must_use]
pub fn warnings(world: &World) -> Vec<GateWarning> {
    kept(world).into_iter().filter_map(|k| Some(GateWarning { op: k.ops.into_iter().next()?, kind: KEPT_STOCK_MATERIAL, message: k.words })).collect()
}

/// The lines for a file with the operations `ops`, or with all.
#[must_use]
pub fn texts(world: &World, ops: Option<&[String]>) -> Vec<String> {
    kept(world).into_iter().filter(|k| ops.is_none_or(|ops| k.ops.iter().any(|op| ops.contains(op)))).map(|k| k.words).collect()
}
