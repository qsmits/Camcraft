//! The Issues rows of the workholding that does not stand at the machined
//! stock of its setup (#8305, `camcraft_app::seat_check`): what is wrong, how
//! far it moves, and one button that seats it again. Nothing moves before
//! the button. The Fixture row of the Checks tab reads the same findings, so
//! it never says "passed" over a vise that stands in the wrong place.
//!
//! The findings can run the program simulation, so they are read once for
//! each change of the document (the #2238 frame-cost rule in
//! `crates/ui/AGENTS.md`).
//! Provenance: our own code; no HSMWorks material involved.

use std::sync::{Arc, Mutex};

use camcraft_app::seat_check::{self, Finding};

use super::checks::{CheckRow, Verdict};
use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

/// One finding, and whether it holds the post.
type Found = Arc<Vec<(Finding, bool)>>;

/// The one slot: the document, its revision, and what was found.
#[derive(Default)]
pub(crate) struct SeatRows {
    slot: Mutex<Option<(u64, u64, Found)>>,
}

fn found(state: &State) -> Found {
    let key = (state.history.identity(), state.doc_version);
    let read = || {
        let _span = crate::frame_cost::span("issues_seat_rows");
        let w = &state.world;
        Arc::new(seat_check::findings(w).into_iter().map(|f| { let holds = seat_check::holds(w, &f); (f, holds) }).collect::<Vec<_>>())
    };
    match state.checks_cache.seats.slot.lock() {
        Ok(mut slot) => match slot.as_ref() {
            Some((id, docs, f)) if (*id, *docs) == key => Arc::clone(f),
            _ => {
                let f = read();
                *slot = Some((key.0, key.1, Arc::clone(&f)));
                f
            }
        },
        Err(_) => read(),
    }
}

pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    found(state)
        .iter()
        .map(|(f, holds)| {
            let level = if *holds { Level::Failed } else { Level::Review };
            let (cause, fix) = match &f.refusal {
                Some(why) => (format!("{}. It cannot be seated again as it is: {why}.", f.text()), Fix::ShowFixture(f.fixture.clone())),
                None => (format!("{}.", f.text()), Fix::SeatFixture(f.fixture.clone())),
            };
            IssueRow { level, cause, fix, op: None }
        })
        .collect()
}

/// The Fixture row of the Checks tab: a pass was judged against steel that
/// stands in another place on the machine.
pub(crate) fn judged(state: &State, row: CheckRow) -> CheckRow {
    if row.verdict != Verdict::Passed && row.verdict != Verdict::Partial {
        return row;
    }
    let found = found(state);
    match found.iter().find(|(_, holds)| *holds) {
        Some((f, _)) => CheckRow { verdict: Verdict::Failed, cause: format!("{}.", f.text()), ..row },
        None => match found.first() {
            Some((f, _)) => CheckRow { verdict: Verdict::Partial, cause: format!("{}.", f.text()), ..row },
            None => row,
        },
    }
}
