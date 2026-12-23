//! The Review row of a wire cut whose start lies inside the stock on no
//! known hole (after the final review of the wire flow): a wire cannot be
//! threaded in a solid plate, so the row asks to make sure the hole is
//! drilled. The post still writes. The verifier's own reading
//! (`operation::wire_verify::start_warnings`), the same words that MCP's
//! verify and the post gate carry. `document_rows` keeps the rows while
//! nothing that they read changed.
//! Provenance: our own glue; no vendor material.

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

pub(super) fn rows(state: &State) -> Vec<IssueRow> {
    camcraft_app::operation::wire_verify::start_warnings(&state.world)
        .into_iter()
        .map(|w| IssueRow { level: Level::Review, cause: w.message, fix: Fix::Open(w.op), op: None, say: Default::default() })
        .collect()
}
