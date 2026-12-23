//! The Issues rows of the tool numbers that a change of the machine changed
//! (D17, flow v2 4.6): "Setup2: T12 is T2 now, EM-1000-4FL." A control whose
//! table was not changed with it loads another tool, so each row stands until
//! the user says that the number is right, or states another one. Built once
//! for each change of the document (the #2238 frame-cost rule).
//! Provenance: our own code; no HSMWorks material involved.

use std::sync::{Arc, Mutex};

use camcraft_app::tool_numbers_moved::{self, Pending};

use super::rows::{Fix, IssueRow, Level, Say};
use crate::state::State;

/// The document, its revision, and its changes that nobody confirmed.
type Read = (u64, u64, Arc<Vec<Pending>>);

/// The one slot of the last reading.
#[derive(Default)]
pub(crate) struct NumberReasons(Mutex<Option<Read>>);

/// The changes that nobody confirmed, read once for each document revision.
pub(crate) fn pending(state: &State) -> Arc<Vec<Pending>> {
    let (id, docs) = (state.history.identity(), state.doc_version);
    let read = || Arc::new(tool_numbers_moved::pending(&state.world));
    let Ok(mut slot) = state.checks_cache.numbers.0.lock() else { return read() };
    match slot.as_ref() {
        Some((i, d, seen)) if (*i, *d) == (id, docs) => Arc::clone(seen),
        _ => {
            let found = read();
            *slot = Some((id, docs, Arc::clone(&found)));
            found
        }
    }
}

pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    pending(state)
        .iter()
        .map(|p| {
            let Pending { tool, setup, from, to, machine } = p;
            let whose = if setup.is_empty() { String::new() } else { format!("{setup}: ") };
            let title = format!("{whose}T{from} is T{to} now, {tool}.");
            let cause = format!(
                "{title} The setup is on {machine}, and the tool has the number T{to} there. \
                 The program calls T{to}: look in the tool table of the control that this tool stands at T{to}. \
                 To keep T{from}, open the tool and type {from} for {machine}."
            );
            let say = Say { title: Some(title), facts: format!("check the tool table of {machine}"), ..Say::default() };
            IssueRow { level: Level::Review, cause, fix: Fix::CheckNumber(tool.clone(), setup.clone()), op: None, say }
        })
        .collect()
}
