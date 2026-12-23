//! Owner's version only, not for a PR (coordinator, 23 Dec): the turning paths
//! of this version are known to be wrong in direction and approach (#8351,
//! #8352), and their repair is not in it. The Issues list and the Post window
//! say so on each job with a lathe setup. It is a point to look at and holds
//! nothing. This file, its two calls and its test go with the repair.
//! Provenance: our own words; no vendor material.

use camcraft_app::machine::Kind;
use camcraft_app::operation::Family;
use camcraft_app::{model, part_in_spindle, program_entry, setup};

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

pub(crate) const WORDS: &str = "Turning paths are not released: direction and approach are being repaired (#8351). Do not run this program.";
/// The subject of the line in the Post window.
pub(crate) const SUBJECT: &str = "Turning";

/// Does the document turn: a setup on a lathe, or a turning operation?
pub(crate) fn applies(state: &State) -> bool {
    let w = &state.world;
    let names = setup::names(w);
    let lathe = |s: Option<&str>| part_in_spindle::work_kind(w, s) == Kind::Lathe;
    (if names.is_empty() { lathe(None) } else { names.iter().any(|n| lathe(Some(n))) }) || turning_op(state).is_some()
}

fn turning_op(state: &State) -> Option<String> {
    let w = &state.world;
    program_entry::sequence(w).into_iter().find(|(_, e)| model::operation_of(w, e).is_some_and(|o| o.params.kind().info().family() == Family::Turn)).map(|(n, _)| n)
}

pub(super) fn row(state: &State) -> Option<IssueRow> {
    let fix = turning_op(state).map_or(Fix::ShowChecks, Fix::Open);
    applies(state).then(|| IssueRow { level: Level::Review, cause: WORDS.to_owned(), fix, op: None, say: Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui_app::issues_card::rows;

    #[test]
    fn a_lathe_job_says_that_its_paths_are_not_released_and_a_mill_job_does_not() {
        let mut st = State::new();
        assert!(!rows::collect(&st).iter().any(|r| r.cause == WORDS), "no lathe, no word");
        let lathe = camcraft_app::machine::Machine { model: "L".into(), kind: Some("lathe".into()), ..Default::default() };
        st.history.execute(&st.world, camcraft_app::commands::LoadMachine::new(&st.world, "l.mch".into(), Some(lathe)).expect("lathe"));
        st.doc_version += 1;
        let rows = rows::collect(&st);
        let row = rows.iter().find(|r| r.cause == WORDS).expect("the word");
        assert_eq!(row.level, Level::Review, "it counts and holds nothing");
        assert!(!row.say.stops);
    }
}
