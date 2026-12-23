//! Extra world inputs of display-only operation and post verdicts.
//! Provenance: CamCraft's document and post verification laws.

use flecs_ecs::prelude::*;
use std::sync::{Arc, atomic::AtomicU64};
use super::observe_rev;

pub(super) fn observe(world: &World, rev: &Arc<AtomicU64>) {
    // These records also affect the operation state and the full post verdict.
    // Observe their direct writes, in addition to the UI history's revision.
    observe_rev::<crate::schema::Name>(world, rev);
    observe_rev::<crate::schema::Revision>(world, rev);
    observe_rev::<crate::schema::StockMaterial>(world, rev);
    observe_rev::<crate::schema::ToolBody>(world, rev);
    observe_rev::<crate::schema::ToolCutter>(world, rev);
    observe_rev::<crate::schema::ToolAssembly>(world, rev);
    observe_rev::<crate::schema::DocumentComponents>(world, rev);
    observe_rev::<crate::schema::OperationMeta>(world, rev);
    observe_rev::<crate::schema::GenFailure>(world, rev);
    observe_rev::<crate::schema::ProgramEntry>(world, rev);
    observe_rev::<crate::schema::PatternDef>(world, rev);
    observe_rev::<crate::schema::ModelGroupDef>(world, rev);
    observe_rev::<crate::schema::GeometryDef>(world, rev);
    observe_rev::<crate::schema::Sketch>(world, rev);
    observe_rev::<crate::schema::ReducedFidelity>(world, rev);
    observe_rev::<crate::schema::FidelityVouched>(world, rev);
    observe_rev::<crate::schema::Units>(world, rev);
    observe_rev::<crate::schema::PostOptions>(world, rev);
    observe_rev::<crate::schema::PostScriptOptions>(world, rev);
    observe_rev::<crate::schema::ProgramInfo>(world, rev);
    observe_rev::<crate::schema::DocumentWorkOffset>(world, rev);
    observe_rev::<crate::schema::WorkMaterialDef>(world, rev);
    observe_rev::<crate::modeled_threads::ModeledThreads>(world, rev);
    // A proposed block follows its part without an undo step, so the marks of a
    // stock, the source of a zero and the start holes are observed here too.
    observe_rev::<crate::schema::StockSourceOnly>(world, rev);
    observe_rev::<crate::schema::ZeroSource>(world, rev);
    observe_rev::<crate::setup_start_holes::SetupStartHoles>(world, rev);
    observe_tag::<crate::schema::CopiedStock>(world, rev);
    observe_tag::<crate::schema::ProposedStock>(world, rev);
}

/// A tag has no value to set: it comes and it goes.
fn observe_tag<T: ComponentId>(world: &World, rev: &Arc<AtomicU64>) {
    let rev = Arc::clone(rev);
    world.observer::<flecs::OnAdd, ()>().add_event(flecs::OnRemove).with(T::id()).each_entity(move |_, _| {
        rev.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    });
}

#[cfg(test)]
#[path = "display_revision_inputs_tests.rs"]
mod tests;
