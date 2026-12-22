//! The conditional project file step of a tool number on one machine (flow v2
//! 4.6, D17). Own design note: the conditional-step pattern of
//! `max_chip_load_version.rs`.

use serde::{Deserialize, Serialize};

use super::file::PROJECT_VERSION;
use super::proposed_stock_version::PROPOSED_STOCK_PROJECT_VERSION;

/// One stated number: the machine by its mount path, and the number there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumberOnDto {
    pub machine: String,
    pub number: u32,
}

/// v109, conditional: a tool has another number on a machine (`numbers_on`).
/// An older reader ignores the unknown key and would post the tool's own
/// number there, which can load another tool. It must refuse the file by its
/// version instead. A file without such a number keeps the version it had.
pub const TOOL_NUMBERS_ON_PROJECT_VERSION: u32 = 109;
const _: () = assert!(
    TOOL_NUMBERS_ON_PROJECT_VERSION > PROPOSED_STOCK_PROJECT_VERSION,
    "the step of a tool number on a machine must stand above every other conditional step"
);

/// The newer of `prev` and the v109 step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if TOOL_NUMBERS_ON_PROJECT_VERSION > prev { TOOL_NUMBERS_ON_PROJECT_VERSION } else { prev }
}

/// The version a save writes: `below` (the version of every other step), or
/// v109 when a tool states a number on a machine.
pub(super) fn written(below: u32, holds_number: bool) -> u32 {
    if holds_number { below.max(TOOL_NUMBERS_ON_PROJECT_VERSION) } else { below }
}

/// The version a loaded file reads as: the v109 step adds one key to the
/// current project shape, so it reads natively.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == TOOL_NUMBERS_ON_PROJECT_VERSION && TOOL_NUMBERS_ON_PROJECT_VERSION > PROJECT_VERSION {
        PROJECT_VERSION
    } else {
        version
    }
}

/// Why the stated numbers of a file cannot be meant: a number that no tool can
/// have, or two numbers on one machine.
pub(super) fn refusal(numbers: &[NumberOnDto]) -> Option<String> {
    numbers.iter().enumerate().find_map(|(i, n)| {
        if !crate::tool_numbers::valid(n.number) {
            return Some(format!("tool number {} on '{}' is outside {}", n.number, n.machine, crate::tool_numbers::RANGE_TEXT));
        }
        let twice = numbers.iter().take(i).any(|m| m.machine == n.machine);
        twice.then(|| format!("two tool numbers on '{}'", n.machine))
    })
}

// v109 is not the next ladder number (see `max_chip_load_version.rs`).
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v109 reads as the v88 shape: map the step of a tool number on a machine again when PROJECT_VERSION moves"
);
