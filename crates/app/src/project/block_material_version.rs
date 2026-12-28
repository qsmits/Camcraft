//! The conditional project file step of a setup that reads the material of the stock that it
//! takes over. Own design note: the conditional-step pattern of
//! `max_chip_load_version.rs`.

use super::file::PROJECT_VERSION;
use super::{EntityDto, proposed_stock_version::PROPOSED_STOCK_PROJECT_VERSION};

/// Conditional: a setup says `block_material`. An older reader takes the word of the setup's own
/// stock, else the document's: it would run another row of each tool there, and post another
/// speed. It must refuse the file by its version instead. A file in which both readings are the
/// same has no such key and keeps the version it had.
pub const BLOCK_MATERIAL_PROJECT_VERSION: u32 = 115;
const _: () = assert!(BLOCK_MATERIAL_PROJECT_VERSION > PROPOSED_STOCK_PROJECT_VERSION, "this step must stand above every other conditional step");

/// The setups that say it (`stock_material::settle`).
pub(super) fn said(entities: &[EntityDto]) -> Vec<String> {
    entities.iter().filter(|e| e.setup.as_ref().is_some_and(|s| s.block_material)).map(|e| e.name.clone()).collect()
}

/// The newer of `prev` and this step: the last link of `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if BLOCK_MATERIAL_PROJECT_VERSION > prev { BLOCK_MATERIAL_PROJECT_VERSION } else { prev }
}

/// The version a save writes: `below` (the version of every other step), or this step.
pub(super) fn written(below: u32, entities: &[EntityDto]) -> u32 {
    if said(entities).is_empty() { below } else { below.max(BLOCK_MATERIAL_PROJECT_VERSION) }
}

/// The version a loaded file reads as: this step adds one key to the current project shape.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == BLOCK_MATERIAL_PROJECT_VERSION { PROJECT_VERSION } else { version }
}

// This is not the next ladder number (see `max_chip_load_version.rs`).
const _: () = assert!(PROJECT_VERSION == 88, "this step reads as the v88 shape: map it again when PROJECT_VERSION moves");
