//! The conditional project file step of a proposed stock (flow slice 6).
//! Own design note: the conditional-step pattern of
//! `max_chip_load_version.rs`.

use super::contour_tab_version::CONTOUR_TAB_PROJECT_VERSION;

/// v907, conditional: a stock is a proposal that nobody confirmed
/// (`stock_proposed`). An older reader ignores the unknown key and would
/// generate and post from the proposal as from a stated stock. It must
/// refuse the file by its version instead. A file without a proposal keeps
/// the version it had, so the step ends when the user states the stock.
pub const PROPOSED_STOCK_PROJECT_VERSION: u32 = super::preview_versions::PROPOSED_STOCK;
const _: () = assert!(
    PROPOSED_STOCK_PROJECT_VERSION > CONTOUR_TAB_PROJECT_VERSION,
    "the proposed stock step must stand above every other conditional step"
);

/// The newer of `prev` and the v907 step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if PROPOSED_STOCK_PROJECT_VERSION > prev { PROPOSED_STOCK_PROJECT_VERSION } else { prev }
}

/// The version a save writes: `below` (the version of every other step), or
/// v907 when a stock is a proposal.
pub(super) fn written(below: u32, holds_proposal: bool) -> u32 {
    if holds_proposal { below.max(PROPOSED_STOCK_PROJECT_VERSION) } else { below }
}
