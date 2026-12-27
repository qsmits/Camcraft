//! The twin of a document: a second world on the same thread, where a step of
//! several commands is tried out before the document sees it. A refused step then
//! leaves no trace in the document, no counter of a stock included.
//!
//! - **Every component of the census** that is a value of the document, one by one.
//!   A component that this list does not name fails a test.
//! - **The same meshes**: the facets are shared, so an answer that is kept for the
//!   document (the machined stock, the findings of the seat check, the print of a mesh)
//!   serves the twin.
//! - **A command that was built on the twin runs on the document**: a command names
//!   its entities and holds no key of a world.
//!
//! [`super::Staged`] is the copy for another thread: through the project file, and
//! proven. That costs a save and an open, which no click on a page can pay.
//!
//! Provenance: our own code over flecs_ecs.

use flecs_ecs::prelude::*;

use crate::fixture_clearance::FixtureClearanceThreshold;
use crate::modeled_threads::ModeledThreads;
use crate::operation::ProbeResults;
use crate::operation::planner_choice::PlannerChoice;
use crate::post_source::{PostRef, PostSource};
use crate::schema::*;
use crate::stock_proposal::ProposedStock;

macro_rules! carried {
    (values: $($v:ident),+; tags: $($t:ident),+; document: $($d:ident),+ $(,)?) => {
        /// The components that a twin holds, but the three that [`of`] writes by hand.
        #[cfg(test)]
        const CARRIED: &[&str] = &[$(stringify!($v),)+ $(stringify!($t),)+ $(stringify!($d)),+];

        fn entity(world: &World, e: Entity, twin: &World) {
            let (from, to) = (e.entity_view(world), twin.entity());
            if let Some(n) = from.try_get::<&Name>(|n| Name(n.0.clone())) {
                to.set(n);
            }
            if let Some(f) = from.try_get::<&Facets>(|f| Facets { tris: f.tris.clone() }) {
                to.set(f);
            }
            if let Some(s) = from.try_get::<&StockDef>(|s| StockDef { shape: s.shape.clone() }) {
                to.set(s);
            }
            $(if let Some(v) = from.try_get::<&$v>(|v| v.clone()) {
                to.set(v);
            })+
            $(if from.has($t) {
                to.add($t);
            })+
        }

        fn document(world: &World, twin: &World) {
            $(if let Some(v) = world.try_get::<&$d>(|v| v.clone()) {
                twin.set(v);
            })+
        }
    };
}

carried! {
    values: Location, Revision, GeoSig, GeomPrintMemo, ReducedFidelity, FidelityVouched, StepBudget, StepSource, ModelSource, MeshOpen,
        SolidRanges, SourceFaces, BrepFaces, StockSourceOnly, StockMaterial, Sketch, WcsFlip, WcsStockAnchor, ToolDef,
        ToolBody, ToolCutter, ToolAssembly, Operation, OperationMeta, ProgramEntry, PatternDef, ModelGroupDef, GeometryDef,
        Toolpath, ProbeResults, GenFailure, PostRef, PostSource, SetupDef, FixtureDef, ModeledThreads, PlannerChoice;
    tags: CopiedStock, ProposedStock, Wcs;
    document: DocumentComponents, Units, MachineDef, PostRef, PostSource, PostOptions, PostScriptOptions, ProgramInfo,
        DocumentWorkOffset, WorkMaterialDef, RibbonPins, ActiveSetup, FixtureClearanceThreshold, PlannerChoice,
}

/// The twin of `world` as it stands.
#[must_use]
pub fn of(world: &World) -> World {
    let twin = crate::world::bare_world();
    for (_, e) in crate::model::named_entities(world) {
        entity(world, e, &twin);
    }
    document(world, &twin);
    twin
}

#[cfg(test)]
#[path = "twin_tests.rs"]
mod tests;
