//! The stock that a setup takes over from the setup before it, in the words of
//! the page and with its state (flow v2 4.3): "As Setup1 leaves it", "Up to
//! date with Setup1", "Out of date". Words only: the generators, the program
//! simulation and the post keep their own reading.
//! Provenance: our own design notes (flow v2 4.3); no outside source.

use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::model;

use crate::operation_state::{OperationState, Word};
use crate::regenerate_actions::stale_of_setup;
use crate::state::State;

/// The choice of a stock that comes from the setup `prev`.
#[must_use]
pub(crate) fn as_left(prev: &str) -> String {
    format!("As {prev} leaves it")
}

/// The choice of a block of the setup's own.
pub(crate) const OWN: &str = "Its own stock";

/// What the block of a setup is that cannot take what `prev` leaves.
#[must_use]
pub(crate) fn raw_block(prev: &str) -> String {
    format!("This is the raw block. The cuts of {prev} are not in it.")
}

/// The choice of `setup` in words; `None` for the first setup.
#[must_use]
pub(crate) fn words(state: &State, setup: &str) -> Option<String> {
    let prev = setup_stock::previous(&state.world, setup)?;
    Some(match setup_stock::effective(&state.world, setup)? {
        StockSource::FromPrevious => as_left(&prev),
        StockSource::Own => OWN.to_owned(),
    })
}

/// The setup `name` takes what the setup before it leaves.
#[must_use]
pub(crate) fn taken(state: &State, name: Option<&str>) -> bool {
    name.is_some_and(|n| setup_stock::effective(&state.world, n) == Some(StockSource::FromPrevious))
}

/// How a carried stock stands beside the setups that it comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Carry {
    /// Every cut before it is generated and current.
    Current(String),
    /// This setup has toolpaths that are older than their inputs, or that the
    /// last generation refused: what it leaves is not what it will leave.
    OutOfDate(String),
    /// This setup has operations without a toolpath: their cuts are not in it.
    Unfinished(String),
}

impl Carry {
    /// The state as the page writes it.
    #[must_use]
    pub(crate) fn words(&self) -> String {
        match self {
            Self::Current(prev) => format!("Up to date with {prev}"),
            Self::OutOfDate(_) => "Out of date".to_owned(),
            Self::Unfinished(prev) => format!("{prev} is not generated yet"),
        }
    }
}

/// The state of the stock that `name` takes over; `None` when it takes none.
/// The setups before it are read back to the one that starts from its own
/// block; the last one of them that is behind is named.
#[must_use]
pub(crate) fn carry(state: &State, name: &str) -> Option<Carry> {
    let w = &state.world;
    let before = setup_stock::previous(w, name).filter(|_| taken(state, Some(name)))?;
    let mut unfinished = None;
    let mut cur = name.to_owned();
    while taken(state, Some(&cur)) {
        let Some(prev) = setup_stock::previous(w, &cur) else { break };
        for (_, e) in camcraft_app::setup::operation_order(w) {
            let Some(op) = model::operation_of(w, &e) else { continue };
            if !camcraft_app::setup::belongs(w, op.setup.as_deref(), &prev) {
                continue;
            }
            match OperationState::read(state, &e).word {
                Word::Stale | Word::Failed | Word::Blocked | Word::Waiting => return Some(Carry::OutOfDate(prev)),
                Word::Never => unfinished = unfinished.or(Some(prev.clone())),
                Word::PostRefused | Word::Incomplete | Word::Review | Word::UpToDate | Word::Suppressed | Word::CheckAgain => {}
            }
        }
        cur = prev;
    }
    Some(unfinished.map_or(Carry::Current(before), Carry::Unfinished))
}

/// The setups whose stock is older than a setup before them, each with that
/// one: it has toolpaths to regenerate. A toolpath that was never made or was
/// refused is told elsewhere: regenerating is not its fix.
#[must_use]
pub(crate) fn out_of_date(state: &State) -> Vec<(String, String)> {
    camcraft_app::setup::names(&state.world)
        .into_iter()
        .filter_map(|name| match carry(state, &name)? {
            Carry::OutOfDate(prev) if !stale_of_setup(state, Some(&prev)).is_empty() => Some((name, prev)),
            _ => None,
        })
        .collect()
}
