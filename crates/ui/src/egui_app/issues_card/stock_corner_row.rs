//! #8438: a stored work zero that sits off the material an earlier setup left.
//! Provenance: our own Issues row. No vendor material.

use camcraft_app::setup;

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

pub(crate) fn collect(state: &State, out: &mut Vec<IssueRow>) {
    for name in setup::names(&state.world) {
        // The review of the same zero (`setup_refusals`) says what changed: one row.
        if out.iter().any(|r| matches!(&r.fix, Fix::SetWorkZero(n) if *n == name)) {
            continue;
        }
        let Some(cause) = crate::stock_corner_cache::off_line(state, &name) else {
            continue;
        };
        out.push(IssueRow {
            level: Level::Review,
            say: super::rows::Say { title: Some(cause.clone()), ..Default::default() },
            cause,
            fix: Fix::ChooseOffset(name),
            op: None,
        });
    }
}
