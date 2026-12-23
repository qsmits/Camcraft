//! The "Start holes" row in the Stock group of a wire EDM setup (flow slices 50
//! and 51a): how many there are, which drilled holes of an earlier setup make
//! them ("2 · Drill1 of Setup1"), and a button that takes those holes over. A
//! tie that does not hold is said here and in Issues; nothing moves by itself.
//! Provenance: our own page design (flow v2 3.3, 4.3).

use std::sync::{Arc, Mutex};

use egui::Ui;

use camcraft_app::commands::setup_start_holes::SetStartHoles;
use camcraft_app::machine::Kind;
use camcraft_app::setup_start_holes::{self as store, HoleTie, StartHole};
use camcraft_app::start_hole_tie::{self, DrilledHole};
use camcraft_app::{setup, setup_mount};

use crate::state::{ErrorScope, State};

use super::super::browser_tree::count;
use super::super::layout::{grammar, kit_button};

/// The row of the start holes.
pub(in crate::egui_app) const START_HOLES: &str = "Start holes";

/// What the page and Issues say of the start holes of one setup.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::egui_app) struct Facts {
    setup: String,
    /// "2 · Drill1 of Setup1, 1 set by hand"; `None` without a start hole.
    pub words: Option<String>,
    /// Why ties do not hold, each reason once, with the numbers of its holes.
    pub broken: Vec<(String, Vec<usize>)>,
    /// The drilled holes that no start hole is tied to yet.
    free: Vec<DrilledHole>,
    /// The holes drilled through the part that are no way through for the
    /// wire, and why ("Drill1 does not go through the stock: ...").
    short: Vec<String>,
    /// The wire the holes are judged for, and where it comes from.
    wire: String,
}

/// The document, its revision, and the facts read from it.
type Read = (crate::egui_app::issues_card::checks_cache::Key, Arc<Vec<Facts>>);

/// The facts of the wire setups, read once for each change of the document
/// (the #2238 frame-cost rule): they walk the toolpaths of the drillings.
#[derive(Default)]
pub(crate) struct StartHoleFacts(Mutex<Option<Read>>);

pub(in crate::egui_app) fn facts(state: &State) -> Arc<Vec<Facts>> {
    let key = crate::egui_app::issues_card::checks_cache::Key::of(state);
    let read = || {
        let wire = |n: &String| setup_mount::kind_of_setup(&state.world, Some(n)) == Kind::WireEdm;
        Arc::new(setup::names(&state.world).iter().filter(|n| wire(n)).map(|n| of(state, n)).collect::<Vec<_>>())
    };
    let Ok(mut slot) = state.checks_cache.start_holes.0.lock() else { return read() };
    match slot.as_ref() {
        Some((was, seen)) if *was == key => Arc::clone(seen),
        _ => {
            let found = read();
            *slot = Some((key, Arc::clone(&found)));
            found
        }
    }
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

/// "Start holes 1, 2: 'Drill1' is suppressed, so it makes no hole".
fn line((why, at): &(String, Vec<usize>)) -> String {
    let holes = at.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
    format!("Start hole{} {holes}: {why}", if at.len() == 1 { "" } else { "s" })
}

/// The setups with a tie that does not hold: how many holes are not made, and why.
pub(in crate::egui_app) fn broken(state: &State) -> Vec<(String, usize, Vec<String>)> {
    let of = |f: &Facts| (f.setup.clone(), f.broken.iter().map(|b| b.1.len()).sum(), f.broken.iter().map(line).collect());
    facts(state).iter().filter(|f| !f.broken.is_empty()).map(of).collect()
}

/// The row of `setup`. `asked`: how many start points the operations ask for,
/// said while the setup states no start hole.
pub(super) fn row(ui: &mut Ui, state: &mut State, setup: &str, asked: &str) {
    let Facts { words, broken, free, short, wire, .. } = facts(state).iter().find(|f| f.setup == setup).cloned().unwrap_or_default();
    let mut take = false;
    grammar::value(ui, START_HOLES, words.as_deref().unwrap_or(asked));
    if !free.is_empty() {
        // On its own line: a row of the page is one line high.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            let label = format!("Take {}", count(free.len(), "drilled hole"));
            let tip = format!("Tie a start hole to each hole that an earlier setup drills through the stock, with room for {wire}");
            take = kit_button(ui, true, false, &label).on_hover_text(tip).clicked();
        });
    }
    for (i, why) in short.iter().enumerate() {
        solidcraft_ui_kit::check_status_line(ui, &format!("start-hole-short-{i}"), why, solidcraft_ui_kit::CheckStatus::Warning);
    }
    for (i, why) in broken.iter().map(line).enumerate() {
        solidcraft_ui_kit::check_status_line(ui, &format!("start-hole-broken-{i}"), &why, solidcraft_ui_kit::CheckStatus::Warning);
    }
    if take {
        take_over(state, setup, free);
    }
}

/// Add a tied start hole for each of `from`, as one undo step. One that stands
/// there without a tie gets it.
fn take_over(state: &mut State, setup: &str, from: Vec<DrilledHole>) {
    let mut holes = store::of(&state.world, setup);
    let n = from.len();
    for s in from {
        let tie = HoleTie { op: s.op, at: s.at };
        match holes.iter_mut().find(|h| h.made_by.is_none() && (h.at[0] - s.at[0]).hypot(h.at[1] - s.at[1]) <= start_hole_tie::SAME_HOLE) {
            Some(hole) => hole.made_by = Some(tie),
            None => holes.push(StartHole { at: s.at, made_by: Some(tie), legacy: false }),
        }
    }
    match SetStartHoles::new(&state.world, setup, holes) {
        Ok(command) => {
            state.execute_edit(command);
            *state.status = format!("{setup}: {} tied to drilled holes", count(n, "start hole"));
        }
        Err(err) => state.refuse(ErrorScope::Setup, format!("start holes not taken over: {err}")),
    }
}

#[cfg(test)]
#[path = "start_hole_row_tests.rs"]
mod tests;
