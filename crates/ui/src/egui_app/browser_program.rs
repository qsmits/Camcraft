//! Program order and distinct tool counts for browser rows.
//! Provenance: CamCraft setup membership and the program entry sequence.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
#[cfg(test)]
use camcraft_app::model;
use camcraft_app::{operation, program_entry, setup};
use camcraft_app::world::Entity;
use crate::state::State;

pub(super) struct SetupRows {
    pub(super) ops: Vec<(String, Entity)>,
    #[cfg(test)]
    pub(super) tools: usize,
}

#[derive(Default)]
struct Reading {
    revision: (u64, u64),
    contexts: HashMap<Option<String>, Arc<SetupRows>>,
}

#[derive(Default)]
pub(crate) struct Program(Mutex<Reading>);

/// Include Pause and Home in the same order as the operations. None
/// requests the entire program, including the implicit setup.
pub(super) fn setup_ops(state: &State, ctx: Option<&str>) -> Arc<SetupRows> {
    let w = &state.world;
    let revision = (state.history.revision().get(), operation::display_revision(w));
    let mut reading = state.frame_cache.program.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if revision != reading.revision {
        reading.contexts.clear();
        reading.revision = revision;
    }
    Arc::clone(reading.contexts.entry(ctx.map(str::to_owned)).or_insert_with(|| {
        let _span = crate::frame_cost::span("browser/sequence.build");
        let ops: Vec<_> = program_entry::sequence(w).into_iter().filter(|(_, e)| {
            ctx.is_none_or(|s| setup::belongs(w, program_entry::declared_setup(w, e).as_deref(), s))
        }).collect();
        #[cfg(test)]
        let tools = ops.iter().filter_map(|(_, e)| model::with_operation(w, e, |op| op.tool.clone()))
            .collect::<std::collections::HashSet<_>>().len();
        Arc::new(SetupRows {
            ops,
            #[cfg(test)]
            tools,
        })
    }))
}

#[cfg(test)]
#[path = "browser_program_tests.rs"]
mod tests;
