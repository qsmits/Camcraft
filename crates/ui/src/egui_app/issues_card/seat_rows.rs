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

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use camcraft_app::accessory::ShankHolder;
use camcraft_app::geometry::{Aabb, Point3};
use camcraft_app::seat_check::{self, Finding};

use super::checks_cache::Key;
use super::checks::{CheckRow, Verdict};
use super::rows::{Fix, HeldBy, IssueRow, Level, Say};
use crate::state::State;

/// One finding, and whether it holds the post.
type Found = Arc<Vec<(Finding, bool)>>;

/// Values by name, for one document and revision.
type ByName<T> = Mutex<Option<(Key, BTreeMap<String, T>)>>;

/// Why the seat of a shank holder is not known, and the operation to generate
/// first when that is what is missing.
#[derive(Clone)]
pub(crate) struct NoSeat {
    pub(crate) why: String,
    pub(crate) generate: Option<String>,
}

/// The one slot: the document, its revision, and what was found.
#[derive(Default)]
pub(crate) struct SeatRows {
    slot: Mutex<Option<(Key, Found)>>,
    /// The box that each setup holds, and the opening that each vise asks
    /// for, at the same document and revision.
    boxes: ByName<Option<Aabb>>,
    openings: ByName<Option<f64>>,
    parallels: ByName<Result<camcraft_app::commands::accessory::Preview, String>>,
    #[cfg(test)]
    preview_reads: std::cell::Cell<u64>,
    /// Where each shank holder belongs, or why that is not known (42k).
    shanks: ByName<Result<Point3, NoSeat>>,
    /// The holds on fixtures that were judged by the box round them.
    boxed: ByName<Vec<camcraft_app::fixture_carried::BoxHold>>,
}

/// `read` for `key`, once for each change of the document.
fn once<T: Clone>(state: &State, slot: &ByName<T>, key: &str, read: impl Fn() -> T) -> T {
    let revision = Key::of(state);
    let Ok(mut slot) = slot.lock() else { return read() };
    if slot.as_ref().is_none_or(|(was, _)| *was != revision) {
        *slot = Some((revision, BTreeMap::new()));
    }
    match slot.as_mut() {
        Some((_, values)) => values.entry(key.to_owned()).or_insert_with(read).clone(),
        None => read(),
    }
}

/// The box that a fit in `setup` stands on (`held_stock::box_to_hold`);
/// `None` without a stock, or when the machined stock is not known.
pub(crate) fn box_of(state: &State, setup: Option<&str>) -> Option<Aabb> {
    once(state, &state.checks_cache.seats.boxes, setup.unwrap_or_default(), || {
        camcraft_app::held_stock::box_to_hold(&state.world, setup, "the vise to").ok()
    })
}

/// One measurement per vise at this revision, shared by both placement doors.
pub(crate) fn parallels(state: &State, setup: Option<&str>, vise: &str) -> Result<camcraft_app::commands::accessory::Preview, String> {
    let seats = &state.checks_cache.seats;
    let asked = format!("{}\0{vise}", setup.unwrap_or_default());
    once(state, &seats.parallels, &asked, || {
        let _span = crate::frame_cost::span("parallel_preview");
        #[cfg(test)]
        seats.preview_reads.set(seats.preview_reads.get() + 1);
        camcraft_app::commands::accessory::preview(&state.world, setup, vise)
    })
}

#[cfg(test)]
pub(crate) fn preview_reads(state: &State) -> u64 {
    state.checks_cache.seats.preview_reads.get()
}

/// The jaw opening that the stock asks for, as vise `name` stands.
pub(crate) fn opening_of(state: &State, name: &str) -> Option<f64> {
    once(state, &state.checks_cache.seats.openings, name, || {
        camcraft_app::commands::SetVise::opening_from_stock(&state.world, name).ok().and_then(|c| c.params().map(|p| p.opening))
    })
}

/// Where the end of the shank of holder `name` (`h`, in `setup`) belongs, or
/// why that is not known.
pub(crate) fn shank_seat_of(state: &State, name: &str, setup: Option<&str>, h: &ShankHolder) -> Result<Point3, NoSeat> {
    once(state, &state.checks_cache.seats.shanks, name, || {
        camcraft_app::commands::shank_turn::seat(&state.world, setup, h).map_err(|e| NoSeat {
            why: e.to_string(),
            generate: camcraft_app::held_stock::to_generate(&state.world, setup).map(|(op, _)| op),
        })
    })
}

fn found(state: &State) -> Found {
    let key = Key::of(state);
    let read = || {
        let _span = crate::frame_cost::span("issues_seat_rows");
        let w = &state.world;
        Arc::new(seat_check::findings(w).into_iter().map(|f| { let holds = seat_check::holds(w, &f); (f, holds) }).collect::<Vec<_>>())
    };
    match state.checks_cache.seats.slot.lock() {
        Ok(mut slot) => match slot.as_ref() {
            Some((was, f)) if *was == key => Arc::clone(f),
            _ => {
                let f = read();
                *slot = Some((key, Arc::clone(&f)));
                f
            }
        },
        Err(_) => read(),
    }
}

/// Does workholding of `setup` stand off its stock, so that the post is held?
pub(crate) fn off_the_stock(state: &State, setup: Option<&str>) -> bool {
    let here = camcraft_app::setup::effective(&state.world, setup);
    found(state).iter().any(|(f, _)| f.level == seat_check::Level::Hold && Some(&f.setup) == here.as_ref())
}

/// A fixture with a coarse mesh that the check of a cut stock holds by its box.
fn boxed(state: &State) -> Vec<IssueRow> {
    let holds = once(state, &state.checks_cache.seats.boxed, "", || camcraft_app::fixture_carried::box_holds(&state.world));
    let row = |h: camcraft_app::fixture_carried::BoxHold| {
        let fix = if h.finer { Fix::ImportFiner(h.fixture.clone()) } else { Fix::ShowFixture(h.fixture.clone()) };
        let title = format!("{} is imported too coarsely for the fixture check.", h.fixture);
        IssueRow { level: Level::Failed, cause: format!("{}.", h.text), fix, op: None, say: Say { title: Some(title), stops: true, ..Say::default() } }
    };
    holds.into_iter().map(row).collect()
}

pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let mut out = boxed(state);
    out.extend(seats(state));
    out
}

fn seats(state: &State) -> Vec<IssueRow> {
    found(state)
        .iter()
        .map(|(f, holds)| {
            let level = match f.level {
                _ if *holds => Level::Failed,
                seat_check::Level::Hold => Level::Review,
                seat_check::Level::Unchecked | seat_check::Level::Note => Level::Note,
            };
            let name = f.fixture.clone();
            let word = f.hang.is_some().then(|| if f.held_unseen() { HeldBy::Unseen } else { HeldBy::Jaws });
            let fix = match (f.seats(), word.is_some()) {
                (true, _) => Fix::SeatFixture(name, word),
                (false, true) if f.held_unseen() => Fix::ConfirmHeld(name),
                (false, true) if f.by_eye() => Fix::ConfirmSeat(name),
                (false, true) => Fix::ConfirmHang(name),
                (false, false) => Fix::ShowFixture(name),
            };
            let hold = f.level == seat_check::Level::Hold;
            let title = if hold && f.from == f.setup {
                let of = if f.setup.is_empty() { String::new() } else { format!("{}: ", f.setup) };
                format!("{of}{} is not on the stock.", f.fixture)
            } else if hold {
                format!("{}: {} is not on the stock that {} leaves.", f.setup, f.fixture, f.from)
            } else {
                format!("{}: {}: {}.", f.setup, f.fixture, f.what)
            };
            let facts = match &f.refusal {
                Some(why) => why.clone(),
                None if f.seats() => f.change(),
                None => String::new(),
            };
            let say = Say { title: Some(title), facts, stops: *holds, ..Say::default() };
            IssueRow { level, cause: format!("{}.", f.text()), fix, op: None, say }
        })
        .collect()
}

/// The Fixture row of the Checks tab: a pass was judged against steel that
/// stands in another place on the machine, or that nobody could judge.
pub(crate) fn judged(state: &State, row: CheckRow) -> CheckRow {
    if row.verdict != Verdict::Passed && row.verdict != Verdict::Partial {
        return row;
    }
    let found = found(state);
    let first = |of: seat_check::Level| found.iter().find(|(f, _)| f.level == of).map(|(f, _)| format!("{}.", f.text()));
    match (first(seat_check::Level::Hold), first(seat_check::Level::Unchecked)) {
        (Some(cause), _) => CheckRow { verdict: Verdict::Failed, cause, ..row },
        (None, Some(cause)) => CheckRow { verdict: Verdict::Partial, cause, ..row },
        (None, None) => row,
    }
}
