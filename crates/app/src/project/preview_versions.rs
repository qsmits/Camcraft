//! The project file numbers of the UI preview line, in one table. Each is a
//! conditional step: a file without the key keeps the number that it had.
//! Main and its open pull requests number their own steps from 104 on, and
//! a preview file must never be read there as one of those. So the preview
//! writes numbers that main will not reach, and main refuses them as newer.
//! A later pull request gives each key its final number.
//! Own design note: the conditional-step pattern of `max_chip_load_version.rs`.

use super::EntityDto;
use super::file::{PROJECT_VERSION, ProjectFile};

pub(super) const PROPOSED_STOCK: u32 = 907;
pub(super) const TOOL_NUMBERS_ON: u32 = 909;
pub(super) const OUTSIDE_OUTLINE: u32 = 912;
/// Files combining #4095 or #6374 (v109) with any preview step must be refused by
/// both main (which lacks the preview keys) and the preview (which lacks them).
pub const DEEP_PECK_PREVIEW_PROJECT_VERSION: u32 = 913;
/// #6645 (v110) with any preview step, for the same reason.
pub const SETUP_PROBE_PREVIEW_PROJECT_VERSION: u32 = 914;

/// The number that a save writes, the number that this line wrote before, and
/// the key that the step is for.
pub const PREVIEW_STEPS: [(u32, Option<u32>, &str); 5] = [
    (PROPOSED_STOCK, Some(107), "stock_proposed"),
    (TOOL_NUMBERS_ON, Some(109), "numbers_on, numbers_moved"),
    (OUTSIDE_OUTLINE, None, "area.outside_outline_only, wall_top"),
    (DEEP_PECK_PREVIEW_PROJECT_VERSION, None, "deep_peck, cached deep or a replaced thread with any preview key"),
    (SETUP_PROBE_PREVIEW_PROJECT_VERSION, None, "a setup-managed probe with any preview key"),
];

pub(super) fn proposed_stock(entities: &[EntityDto]) -> bool {
    entities.iter().any(|entity| entity.stock_proposed)
}

pub(super) fn numbers_on(entities: &[EntityDto]) -> bool {
    let mut tools = entities.iter().filter_map(|entity| entity.tool.as_ref());
    tools.any(|tool| !tool.numbers_on.is_empty() || !tool.numbers_moved.is_empty())
}

/// The version a loaded file reads as. Each step adds keys to the current
/// project shape, so its number reads natively. An older number of this line
/// does so only with its own key in the file: 109 is another step on main.
pub(super) fn read_natively(file: &ProjectFile) -> u32 {
    let own = PREVIEW_STEPS.iter().any(|(number, _, _)| file.version == *number)
        || (file.version == 107 && proposed_stock(&file.entities))
        || (file.version == 109 && (numbers_on(&file.entities) || proposed_stock(&file.entities)));
    if own { PROJECT_VERSION } else { file.version }
}

// The numbers are not the next of the ladder (see `max_chip_load_version.rs`).
const _: () = assert!(
    PROJECT_VERSION == 88,
    "the preview steps read as the v88 shape: map them again when PROJECT_VERSION moves"
);
