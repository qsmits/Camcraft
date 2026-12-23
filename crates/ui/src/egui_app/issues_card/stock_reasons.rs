//! The Issues rows of a setup whose "What <previous setup> leaves behind"
//! stock cannot be carried (#6300, UI audit #6292, group B). The setup
//! page shows a state word and "see Issues"; the reason and the way out
//! are here.
//!
//! The refusals are built once per input (the #2238 frame-cost rule in
//! `crates/ui/AGENTS.md`), not on each frame: the key holds, for each
//! setup in program order, what the carry reads of its record (stock
//! pick, alignment, the setup it is placed relative to) and the kind of
//! its machine, plus the edit revision for the rest (the machines
//! themselves, the datum chain). Only the page gate of the Note is read
//! on each frame.
//! Provenance: our own code; no HSMWorks material involved.

use std::sync::{Arc, Mutex};

use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::machine::Kind;
use camcraft_app::{part_in_spindle, setup, setup_mount, stock_fit, stock_proposal};

use super::rows::{Fix, IssueRow, Level, Say};
use crate::state::{SetupPage, State, UiTarget};

/// A setup whose carry the stock simulation refuses.
#[derive(Debug, PartialEq)]
pub(crate) struct Refusal {
    setup: String,
    prev: String,
    why: String,
    /// The setup takes the carried stock (so the program fails), not its own.
    taking: bool,
}

impl Refusal {
    /// The refusal stops the setup `name`, which takes the carried stock.
    pub(crate) fn stops(&self, name: &str) -> bool {
        self.taking && self.setup == name
    }
}

impl Refusal {
    /// The setup `name` cannot take what the setup before it leaves.
    pub(crate) fn about(&self, name: &str) -> bool {
        self.setup == name
    }
}

/// What a setup's carry reads of its record: pick, alignment, relative-to.
type Inputs = Option<(Option<StockSource>, Option<camcraft_app::schema::Location>, Option<String>)>;

/// What the refusals were built from.
#[derive(PartialEq)]
struct Key {
    docs: u64,
    setups: Vec<(String, Inputs, camcraft_app::machine::Kind)>,
}

impl Key {
    fn of(state: &State) -> Self {
        let w = &state.world;
        let setups = setup::names(w)
            .into_iter()
            .map(|n| {
                let inputs = setup_stock::carry_inputs(w, &n);
                let kind = setup_mount::kind_of_setup(w, Some(&n));
                (n, inputs, kind)
            })
            .collect();
        Self { docs: state.doc_version, setups }
    }
}

/// The document, its revision, and the setups whose stock misses the parts.
type Outside = (u64, u64, Arc<Vec<String>>);

/// The one slot: the key, the refusals built from it, and how often they were built.
#[derive(Default)]
pub(crate) struct StockReasons {
    slot: Mutex<Option<(Key, Arc<Vec<Refusal>>)>>,
    /// The setups whose stated stock does not hold their parts, for the
    /// document revision that they were read at.
    outside: Mutex<Option<Outside>>,
    #[cfg_attr(not(test), allow(dead_code))]
    builds: Mutex<usize>,
}

impl StockReasons {
    /// How many times the refusals were built (the counter test reads it).
    #[cfg(test)]
    pub(crate) fn builds(&self) -> usize {
        self.builds.lock().map_or(0, |n| *n)
    }
}

fn build(state: &State) -> Vec<Refusal> {
    let _span = crate::frame_cost::span("issues_stock_reasons");
    if let Ok(mut n) = state.checks_cache.stock.builds.lock() {
        *n += 1;
    }
    let w = &state.world;
    let mut out = Vec::new();
    for name in setup::names(w) {
        let (Some(prev), Some(why)) = (setup_stock::previous(w, &name), setup_stock::carry_refusal(w, &name)) else { continue };
        let taking = setup_stock::effective(w, &name) == Some(StockSource::FromPrevious);
        out.push(Refusal { setup: name, prev, why, taking });
    }
    out
}

/// The refusals of the document, from the cache while the key stands.
pub(crate) fn refusals(state: &State) -> Arc<Vec<Refusal>> {
    let key = {
        let _span = crate::frame_cost::span("issues_stock_key");
        Key::of(state)
    };
    match state.checks_cache.stock.slot.lock() {
        Ok(mut slot) => match slot.as_ref() {
            Some((k, r)) if *k == key => Arc::clone(r),
            _ => {
                let r = Arc::new(build(state));
                *slot = Some((key, Arc::clone(&r)));
                r
            }
        },
        Err(_) => Arc::new(build(state)),
    }
}

/// The setups with a stock that somebody stated and that does not hold their
/// parts. Read once for each change of the document: it measures the parts.
pub(crate) fn outside(state: &State) -> Arc<Vec<String>> {
    let (id, docs) = (state.history.identity(), state.doc_version);
    let read = || {
        let w = &state.world;
        contexts(w)
            .into_iter()
            .filter(|n| {
                let ctx = Some(n.as_str()).filter(|n| !n.is_empty());
                part_in_spindle::work_kind(w, ctx) == Kind::Mill && !stock_proposal::of_setup(w, ctx) && stock_fit::holds_parts(w, ctx) == Some(false)
            })
            .collect::<Vec<_>>()
    };
    match state.checks_cache.stock.outside.lock() {
        Ok(mut slot) => match slot.as_ref() {
            Some((i, d, names)) if (*i, *d) == (id, docs) => Arc::clone(names),
            _ => {
                let names = Arc::new(read());
                *slot = Some((id, docs, Arc::clone(&names)));
                names
            }
        },
        Err(_) => Arc::new(read()),
    }
}

/// The setups of the document; `""` is the one of a project that names none.
fn contexts(w: &camcraft_app::world::World) -> Vec<String> {
    let names = setup::names(w);
    if names.is_empty() { vec![String::new()] } else { names }
}

/// A stock that somebody stated does not follow the parts (flow slice 6): one
/// review row says that they are not inside it any more. A part that is larger
/// than its stock can be what the user wants, so the post is not held.
fn misfits(state: &State) -> Vec<IssueRow> {
    outside(state)
        .iter()
        .map(|n| {
            let whose = if n.is_empty() { String::new() } else { format!("{n}: ") };
            let title = format!("{whose}the model is not inside its stock.");
            let say = Say { title: Some(title.clone()), facts: "fit the stock around the model, or move the model back".to_owned(), ..Say::default() };
            IssueRow { level: Level::Review, cause: title, fix: Fix::CheckStock(n.clone()), op: None, say }
        })
        .collect()
}

/// Flow v2 4.3: a setup takes what the setup before it leaves, and that one has
/// toolpaths to regenerate. The post is held by those toolpaths themselves.
fn older(state: &State) -> Vec<IssueRow> {
    crate::carried_stock::out_of_date(state)
        .into_iter()
        .map(|(name, prev)| {
            let title = format!("{name}: the stock is older than {prev}.");
            let say = Say { title: Some(title.clone()), facts: format!("regenerate {prev}, then {name}"), ..Say::default() };
            let cause = format!("{title} It starts from what {prev} leaves, and {prev} has toolpaths that are older than their inputs.");
            IssueRow { level: Level::Review, cause, fix: Fix::RegenerateSetup(prev), op: None, say }
        })
        .collect()
}

/// A start hole whose drilled hole is not made (flow slice 50). A wire that
/// starts there is refused at the post by its own rule; the row says why before.
fn start_holes(state: &State) -> Vec<IssueRow> {
    let row = |(name, why): (String, Vec<String>)| {
        let n = why.len();
        let title = format!("{name}: {} not made.", if n == 1 { "a start hole is".to_owned() } else { format!("{n} start holes are") });
        let cause = format!("{title} {}.", why.join("; "));
        let say = Say { title: Some(title), facts: why.into_iter().next().unwrap_or_default(), ..Say::default() };
        IssueRow { level: Level::Review, cause, fix: Fix::CheckStock(name), op: None, say }
    };
    crate::egui_app::setup_home::start_hole_row::broken(state).into_iter().map(row).collect()
}

/// The reasons of the setups that take the carried stock: the stock
/// simulation says the same reason, and does not say it again.
pub(crate) fn taken_reasons(state: &State) -> Vec<String> {
    refusals(state).iter().filter(|r| r.taking).map(|r| r.why.clone()).collect()
}

/// A setup that takes the carried stock and cannot get it blocks the stock
/// simulation (Failed). A setup with its own stock gets a Note, but only
/// while its own Settings page is open.
pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let list = refusals(state);
    let mut out = proposals(state);
    out.extend(misfits(state));
    out.extend(older(state));
    out.extend(start_holes(state));
    for r in list.iter() {
        let (name, prev, why) = (&r.setup, &r.prev, r.why.trim_end_matches('.'));
        let fix = Fix::ShowStockSource(name.clone());
        if r.taking {
            let cause = format!(
                "{name} takes what {prev} leaves behind, and the stock simulation cannot use it. {why}. \
                 To go on, choose \"Its own stock\" for this setup. \
                 You can also hold the part here the way {prev} holds it. A hold flipped over X or Y, or turned about Z, also works."
            );
            let title = format!("{name}: the stock simulation cannot take over the stock that {prev} leaves.");
            let say = Say { title: Some(title), facts: "choose its own stock, or a machine and a hold that can take it over".to_owned(), ..Say::default() };
            out.push(IssueRow { level: Level::Failed, cause, fix, op: None, say });
        } else if matches!(state.pane_target(), UiTarget::SetupNode(n, SetupPage::Settings) if n == *name) {
            let w = &state.world;
            let on = |n: &str| setup_mount::machine_of(w, Some(n));
            let facts = if on(name).0 == on(prev).0 {
                format!("the stock of {prev} cannot be taken over here")
            } else {
                format!("the stock of {prev} cannot be taken over to another machine")
            };
            let cause = format!("{name} cannot take what {prev} leaves behind. {why}.");
            let say = Say { title: Some(format!("{name} starts from the raw block.")), facts, ..Say::default() };
            out.push(IssueRow { level: Level::Note, cause, fix, op: None, say });
        }
    }
    out
}

/// A stock that the window proposed and nobody confirmed: its operations do
/// not generate (`stock_proposal`), so the row stops the post. The button
/// opens the stock, where the user looks at the size and takes or sets it.
fn proposals(state: &State) -> Vec<IssueRow> {
    let w = &state.world;
    contexts(w)
        .into_iter()
        .filter(|n| stock_proposal::of_setup(w, Some(n.as_str()).filter(|n| !n.is_empty())))
        .map(|n| {
            let whose = if n.is_empty() { String::new() } else { format!("{n}: ") };
            let title = format!("{whose}the stock is proposed around the model, and not confirmed.");
            let say = Say { title: Some(title.clone()), facts: "check its size, then use it or set it".to_owned(), stops: true, ..Say::default() };
            let cause = format!("{title} No operation of the setup generates until you use the stock or set it.");
            IssueRow { level: Level::Review, cause, fix: Fix::CheckStock(n), op: None, say }
        })
        .collect()
}
