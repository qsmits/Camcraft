//! The proposed work zero of a lathe setup in the window (`proposed_zero`):
//! the page shows it with a button, and nothing is placed before the click.
//! The fit reads each facet of the part, so one answer is kept for the state
//! of the document.
//! Provenance: our own design; no vendor material.

use std::cell::RefCell;

use camcraft_app::geometry::Point3;

use crate::state::{CommandKind, State};

/// What an answer is good for: the document, its version and the setup.
type Key = (u64, u64, Option<String>);

thread_local! {
    static LAST: RefCell<Option<(Key, Option<Point3>)>> = const { RefCell::new(None) };
}

/// The words of a proposed zero.
pub(crate) const PROPOSED: &str = "proposed: spindle axis, front face";
/// The button that places it.
pub(crate) const USE: &str = "Use this work zero";

/// The proposal of the setup `ctx`, if it has one.
pub(crate) fn proposal(state: &State, ctx: Option<&str>) -> Option<Point3> {
    let key = (state.history.identity(), state.doc_version, ctx.map(str::to_owned));
    if let Some(hit) = LAST.with_borrow(|l| l.as_ref().filter(|(k, _)| *k == key).map(|(_, p)| *p)) {
        return hit;
    }
    let found = camcraft_app::operation::proposed_zero(&state.world, ctx);
    LAST.set(Some((key, found)));
    found
}

/// Place the active setup's zero at `p`, one undo step.
pub(crate) fn place(state: &mut State, p: Point3) {
    state.pending.push_back(CommandKind::SetWcs { pos: [p.x, p.y, p.z], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
}

#[cfg(test)]
#[path = "lathe_zero_tests.rs"]
mod tests;
