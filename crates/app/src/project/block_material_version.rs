//! The conditional project file step of a setup that reads the material of the stock that it
//! takes over. Own design note: the conditional-step pattern of
//! `max_chip_load_version.rs`.

use super::file::PROJECT_VERSION;
use super::{EntityDto, proposed_stock_version::PROPOSED_STOCK_PROJECT_VERSION};

/// Conditional: a setup says `block_material`. `true`: it reads the stock that it takes over. An
/// older reader takes the word of the setup's own stock, else the document's: it would run another
/// row of each tool there, and post another speed. It must refuse the file by its version instead.
/// `false`: the setup keeps its own material since a project of before
/// (`SetupDef::own_material`); an older reader would lose that word at its next save. A file in
/// which both readings are the same, and no setup keeps its own, has no such key and keeps the
/// version it had.
pub const BLOCK_MATERIAL_PROJECT_VERSION: u32 = 116;
const _: () = assert!(BLOCK_MATERIAL_PROJECT_VERSION > PROPOSED_STOCK_PROJECT_VERSION, "this step must stand above every other conditional step");

/// The setups that say it, and what (`stock_material::settle`).
pub(super) fn said(entities: &[EntityDto]) -> Vec<(String, bool)> {
    entities.iter().filter_map(|e| Some((e.name.clone(), e.setup.as_ref()?.block_material?))).collect()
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
