//! The conditional project file step of a feed that nobody gave on another kind than a Face.
//! Own design note: the conditional-step pattern of `max_chip_load_version.rs`.

use super::file::PROJECT_VERSION;
use super::proposed_stock_version::PROPOSED_STOCK_PROJECT_VERSION;
use super::{EntityDto, OperationDto, ParamsDto};

/// Conditional: an operation that is no Face has the mark `open_feeds` (`crate::open_feeds`). An
/// older reader takes the mark on a Face only: it would run the stored F1200 and not the feed of the
/// tool, and lose the mark at its next save. It must refuse the file by its version instead. A mark
/// on a Face is as #9636 has it, without a step.
pub const OPEN_FEEDS_PROJECT_VERSION: u32 = 116;
const _: () = assert!(
    OPEN_FEEDS_PROJECT_VERSION > PROPOSED_STOCK_PROJECT_VERSION,
    "the step of the open feeds must stand above every other conditional step"
);

/// The newer of `prev` and this step: the last link of `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if OPEN_FEEDS_PROJECT_VERSION > prev { OPEN_FEEDS_PROJECT_VERSION } else { prev }
}

/// The version a save writes: `below` (the version of every other step), or this step when an
/// operation needs it.
pub(super) fn written(below: u32, entities: &[EntityDto]) -> u32 {
    let needs = |op: &OperationDto| op.open_feeds.is_some_and(|o| o.any()) && !matches!(op.params, ParamsDto::Face { .. });
    if entities.iter().filter_map(|e| e.operation.as_ref()).any(needs) { below.max(OPEN_FEEDS_PROJECT_VERSION) } else { below }
}

/// The version a loaded file reads as: this step adds no key to the project shape.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == OPEN_FEEDS_PROJECT_VERSION && OPEN_FEEDS_PROJECT_VERSION > PROJECT_VERSION { PROJECT_VERSION } else { version }
}

// This is not the next ladder number (see `max_chip_load_version.rs`).
const _: () = assert!(
    PROJECT_VERSION == 88,
    "the step of the open feeds reads as the v88 shape: map it again when PROJECT_VERSION moves"
);
