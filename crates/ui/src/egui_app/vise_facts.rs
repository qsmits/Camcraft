//! What the setup page says of a built-in vise: the opening that the stock asks
//! for, how far the stock stands over the jaws, and the parallels under it. The
//! stock of a later setup is the machined one, which the program simulation gives:
//! it is read once for each change of the document (the #2238 frame-cost rule in
//! `crates/ui/AGENTS.md`).
//! Provenance: our own code.

use std::sync::Mutex;

use camcraft_app::commands::{SetVise, vise_raise};
use camcraft_app::{fixture, held_stock, model, vise_jaws};

use crate::state::State;

/// Below this two lengths are one, mm: the contact of the seat check.
pub(super) const SAME: f64 = held_stock::TOL;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Facts {
    /// `None`: no stock stands between the jaws, or it is not known.
    pub opening: Option<f64>,
    pub above: Option<f64>,
    /// How much of the height of the stock stands between the jaws.
    pub grip: Option<f64>,
    pub parallels: Option<f64>,
}

/// The facts of one state of one document, by vise.
type Slot = ((u64, u64, Option<u64>), Vec<(String, Facts)>);

#[derive(Default)]
pub(crate) struct ViseFacts {
    slot: Mutex<Option<Slot>>,
    #[cfg(test)]
    reads: std::sync::atomic::AtomicUsize,
}

/// How many times the stock was read for a vise.
#[cfg(test)]
pub(super) fn reads(state: &State) -> usize {
    state.holding.facts.reads.load(std::sync::atomic::Ordering::Relaxed)
}

pub(super) fn of(state: &State, name: &str, setup: Option<&str>) -> Facts {
    // A command moves the history step, and not each one the document version.
    let key = (state.history.identity(), state.doc_version, state.history.top_id());
    let Ok(mut slot) = state.holding.facts.slot.lock() else { return read(state, name, setup) };
    if slot.as_ref().is_none_or(|(of, _)| *of != key) {
        *slot = Some((key, Vec::new()));
    }
    let Some((_, all)) = slot.as_mut() else { return Facts::default() };
    if let Some((_, f)) = all.iter().find(|(n, _)| n == name) {
        return *f;
    }
    let f = read(state, name, setup);
    all.push((name.to_owned(), f));
    f
}

fn read(state: &State, name: &str, setup: Option<&str>) -> Facts {
    let _span = crate::frame_cost::span("ui/properties.setup.vise");
    #[cfg(test)]
    state.holding.facts.reads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let w = &state.world;
    let Some(e) = model::find_by_name(w, name) else { return Facts::default() };
    let Some(p) = fixture::def_of(w, &e).and_then(|d| d.vise) else { return Facts::default() };
    let opening = SetVise::from_stock(w, name, p).ok().and_then(|c| c.params().map(|p| p.opening));
    // Only of a stock that stands between the jaws: a spare vise says nothing.
    let stock = held_stock::box_to_hold(w, setup, "the vise to").ok().filter(|_| opening.is_some());
    let seen = stock.zip(vise_jaws::span_of(w, &e));
    Facts {
        opening,
        above: seen.map(|(b, jaws)| b.max.z - jaws.1),
        grip: seen.map(|(b, jaws)| b.max.z.min(jaws.1) - b.min.z.max(jaws.0)),
        parallels: vise_raise::parallels_in(w, setup, name),
    }
}
