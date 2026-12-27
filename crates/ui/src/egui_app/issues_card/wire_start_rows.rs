//! The Issues rows of the start holes of a wire EDM setup (#3183): a start hole
//! whose drilled hole is not made, and a wire cut whose start is in the stock
//! on no known hole or on the edge of the plate. The rows are for review: the
//! post refuses a start on a hole that is not made by its own rule, and it
//! warns about the other two (`operation::wire_verify::start_warnings`).
//!
//! The facts walk the toolpaths of the drillings, so they are read once for
//! each change of the document (the #2238 frame-cost rule in
//! `crates/ui/AGENTS.md`). The Stock page reads the same facts.
//! Provenance: our own code; no vendor material.

use std::sync::{Arc, Mutex, PoisonError};

use camcraft_app::machine::Kind;
use camcraft_app::posting::GateWarning;
use camcraft_app::start_hole_tie::{self, DrilledHole};
use camcraft_app::{setup, setup_mount, setup_start_holes as store};

use super::rows::{Fix, IssueRow, Level, Say};
use crate::state::State;

/// The start holes of one wire setup.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::egui_app) struct Facts {
    pub setup: String,
    /// "2 · Drill1 of Setup1, 1 set by hand"; `None` without a start hole.
    pub words: Option<String>,
    /// Why ties do not hold, each reason once, with the numbers of its holes.
    broken: Vec<(String, Vec<usize>)>,
    /// The drilled holes that no start hole is tied to yet.
    pub free: Vec<DrilledHole>,
    /// The holes drilled through the part that are no way through for the
    /// wire, and why.
    pub short: Vec<String>,
    /// The wire that the holes are judged for, and where it comes from.
    pub wire: String,
}

/// What was read for one state of the document.
#[derive(Default)]
struct Found {
    setups: Vec<Facts>,
    starts: Vec<GateWarning>,
}

/// The document, its revision, and what was found.
type Read = (u64, u64, Arc<Found>);

/// The one slot.
#[derive(Default)]
pub(crate) struct WireStarts {
    slot: Mutex<Option<Read>>,
}

fn found(state: &State) -> Arc<Found> {
    let key = (state.history.identity(), state.doc_version);
    let mut slot = state.checks_cache.wire_starts.slot.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((id, docs, found)) = slot.as_ref()
        && (*id, *docs) == key
    {
        return Arc::clone(found);
    }
    let _span = crate::frame_cost::span("issues_wire_starts");
    let w = &state.world;
    let wire = |n: &String| setup_mount::kind_of_setup(w, Some(n)) == Kind::WireEdm;
    let found = Arc::new(Found {
        setups: setup::names(w).iter().filter(|n| wire(n)).map(|n| of(state, n)).collect(),
        starts: camcraft_app::operation::wire_verify::start_warnings(w),
    });
    *slot = Some((key.0, key.1, Arc::clone(&found)));
    found
}

/// The facts of the wire setup `setup`.
pub(in crate::egui_app) fn facts(state: &State, setup: &str) -> Facts {
    found(state).setups.iter().find(|f| f.setup == setup).cloned().unwrap_or_default()
}

fn of(state: &State, setup: &str) -> Facts {
    let holes = store::of(&state.world, setup);
    let mut out = Facts { setup: setup.to_owned(), ..Facts::default() };
    let mut from: Vec<String> = Vec::new();
    let mut by_hand = 0usize;
    for (i, hole) in holes.iter().enumerate() {
        let name = match start_hole_tie::made(&state.world, setup, hole) {
            None => {
                by_hand += 1;
                continue;
            }
            Some(Ok(made)) => format!("{} of {}", made.label, made.setup),
            Some(Err(why)) => {
                match out.broken.iter_mut().find(|(w, _)| *w == why) {
                    Some((_, at)) => at.push(i + 1),
                    None => out.broken.push((why, vec![i + 1])),
                }
                "not made".to_owned()
            }
        };
        if !from.contains(&name) {
            from.push(name);
        }
    }
    if by_hand > 0 {
        from.push(if from.is_empty() { "set by hand".to_owned() } else { format!("{by_hand} set by hand") });
    }
    out.words = (!holes.is_empty()).then(|| format!("{} \u{b7} {}", holes.len(), from.join(", ")));
    let tied = |s: &DrilledHole| {
        holes.iter().filter_map(|h| h.made_by.as_ref()).any(|t| t.op == s.op && (t.at[0] - s.at[0]).hypot(t.at[1] - s.at[1]) <= start_hole_tie::SAME_HOLE)
    };
    out.free = start_hole_tie::sources(&state.world, setup).into_iter().filter(|s| !tied(s)).collect();
    // A tied hole that is no way through is said once, by its tie's line.
    out.short = start_hole_tie::not_through(&state.world, setup).into_iter().filter(|l| !out.broken.iter().any(|(w, _)| w == l)).collect();
    out.wire = start_hole_tie::wire_for(&state.world, setup).1;
    out
}

impl Facts {
    /// "Start holes 1, 2: 'Drill1' is suppressed, so it makes no hole".
    pub(in crate::egui_app) fn broken_lines(&self) -> Vec<String> {
        let line = |(why, at): &(String, Vec<usize>)| {
            let holes = at.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
            format!("Start hole{} {holes}: {why}", if at.len() == 1 { "" } else { "s" })
        };
        self.broken.iter().map(line).collect()
    }
}

pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let found = found(state);
    let tie = |f: &Facts| {
        let n: usize = f.broken.iter().map(|b| b.1.len()).sum();
        let title = format!("{}: {} not made.", f.setup, if n == 1 { "a start hole is".to_owned() } else { format!("{n} start holes are") });
        let why = f.broken_lines();
        let cause = format!("{title} {}.", why.join("; "));
        let say = Say { title: Some(title), facts: why.into_iter().next().unwrap_or_default(), ..Say::default() };
        IssueRow { level: Level::Review, cause, fix: Fix::CheckStock(f.setup.clone()), op: None, say }
    };
    let start = |w: &GateWarning| IssueRow { level: Level::Review, cause: format!("{}.", w.message), fix: Fix::Open(w.op.clone()), op: Some(w.op.clone()), say: Say::default() };
    found.setups.iter().filter(|f| !f.broken.is_empty()).map(tie).chain(found.starts.iter().map(start)).collect()
}
