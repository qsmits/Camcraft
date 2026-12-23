//! The row of an operation whose speed nothing checked for its material: the
//! tool does not state what the table is read by (a shipped drill states no
//! tool material). The button opens the row where the user states it.
//! Provenance: our own page over our own check (`chip_pair::unchecked`).

use camcraft_app::model;
use camcraft_app::world::Entity;

use super::rows::{Fix, IssueRow, Level};
use super::say::Say;
use crate::state::State;

/// Read after the operation's own row, which fills the cache. An operation
/// without a toolpath is no issue yet.
pub(super) fn row(state: &State, name: &str, e: &Entity) -> Option<IssueRow> {
    let u = state.checks_cache.holds.unchecked(e)?;
    model::with_toolpath(&state.world, e, |_| ())?;
    let fix = super::refusal_field::field_of(&state.world, e, u.field).map_or_else(|| Fix::Open(name.to_owned()), |key| Fix::Field(name.to_owned(), key));
    Some(IssueRow { level: Level::Review, cause: format!("{name}: {}", u.message), fix, op: Some(name.to_owned()), say: Say::default() })
}
