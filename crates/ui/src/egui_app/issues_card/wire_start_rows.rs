//! The Review row of a wire cut whose start lies inside the stock on no
//! known hole (after the final review of the wire flow): a wire cannot be
//! threaded in a solid plate, so the row asks to make sure the hole is
//! drilled. The post still writes. The verifier's own reading
//! (`operation::wire_verify::start_warnings`), the same words that MCP's
//! verify and the post gate carry; read once for each edit of the document.
//! Provenance: our own glue; no vendor material.

use std::sync::{Arc, Mutex, OnceLock};

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

/// The rows as of one edit of one document (history identity, edit count).
type Read = (u64, u64, Arc<Vec<IssueRow>>);

fn cache() -> &'static Mutex<Option<Read>> {
    static CACHE: OnceLock<Mutex<Option<Read>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let key = (state.history.identity(), state.doc_version);
    let read = || {
        let rows = camcraft_app::operation::wire_verify::start_warnings(&state.world)
            .into_iter()
            .map(|w| IssueRow { level: Level::Review, cause: w.message, fix: Fix::Open(w.op), op: None, say: Default::default() })
            .collect::<Vec<_>>();
        Arc::new(rows)
    };
    let found = match cache().lock() {
        Ok(mut slot) => match slot.as_ref() {
            Some((id, docs, f)) if (*id, *docs) == key => Arc::clone(f),
            _ => {
                let f = read();
                *slot = Some((key.0, key.1, Arc::clone(&f)));
                f
            }
        },
        Err(_) => read(),
    };
    found.as_ref().clone()
}
