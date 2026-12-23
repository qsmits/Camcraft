//! A generated path can rely on a cut that will be left out of the program.
//! Use the same dependency law as the post gate. Provenance: CamCraft #110.

use super::rows::{Fix, IssueRow, Level, Say};
use crate::state::State;

pub(super) fn rows(state: &State) -> Vec<IssueRow> {
    use camcraft_app::active_program;
    if active_program::membership(&state.world).suppressed.is_empty() {
        return Vec::new();
    }
    active_program::suppressed_dependencies(&state.world).into_iter().map(|d| {
        let cause = format!("{} was generated against the cut of suppressed {}. Unsuppress {} or suppress {} too.", d.name, d.gone, d.gone, d.name);
        IssueRow { level: Level::Failed, cause, fix: Fix::Open(d.name.clone()), op: Some(d.name), say: Say::stops() }
    }).collect()
}
