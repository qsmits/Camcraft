//! The conditional project file step of a tool number on one machine (flow v2
//! 4.6, D17). Own design note: the conditional-step pattern of
//! `max_chip_load_version.rs`.

use serde::{Deserialize, Serialize};

use flecs_ecs::prelude::{Entity, World};

use super::file::PROJECT_VERSION;
use super::proposed_stock_version::PROPOSED_STOCK_PROJECT_VERSION;
use crate::tool_numbers_moved::{self, Moved};
use crate::tool_numbers_on;

/// One stated number: the machine by its mount path, and the number there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumberOnDto {
    pub machine: String,
    pub number: u32,
}

/// One number that a machine change changed and nobody confirmed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumberMovedDto {
    pub setup: String,
    pub from: u32,
    pub to: u32,
}

/// The keys of the tool `entity`: its stated numbers and its unconfirmed changes.
pub(super) fn read(world: &World, entity: &Entity) -> (Vec<NumberOnDto>, Vec<NumberMovedDto>) {
    let on = tool_numbers_on::stated(world, entity).into_iter().map(|(machine, number)| NumberOnDto { machine, number });
    let moved = tool_numbers_moved::records(world, entity).into_iter().map(|m| NumberMovedDto { setup: m.setup, from: m.from, to: m.to });
    (on.collect(), moved.collect())
}

/// Write the two keys back onto the tool `entity`.
pub(super) fn land(world: &World, entity: &Entity, tool: &super::ToolDto) {
    tool_numbers_on::land(world, entity, tool.numbers_on.iter().map(|n| (n.machine.clone(), n.number)).collect());
    let moved = tool.numbers_moved.iter().map(|m| Moved { setup: m.setup.clone(), from: m.from, to: m.to });
    tool_numbers_moved::land(world, entity, moved.collect());
}

/// v909 (open point: a final number is chosen when this step reaches its place in the plan; 909 is a number that every build refuses as newer, so no build reads these keys wrongly), conditional: a tool has another number on a machine (`numbers_on`),
/// or a change of its number that nobody confirmed (`numbers_moved`).
/// An older reader ignores the unknown key and would post the tool's own
/// number there, which can load another tool. It must refuse the file by its
/// version instead. A file without such a number keeps the version it had.
pub const TOOL_NUMBERS_ON_PROJECT_VERSION: u32 = 909;
const _: () = assert!(
    TOOL_NUMBERS_ON_PROJECT_VERSION > PROPOSED_STOCK_PROJECT_VERSION,
    "the step of a tool number on a machine must stand above every other conditional step"
);

/// The newer of `prev` and the v909 step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if TOOL_NUMBERS_ON_PROJECT_VERSION > prev { TOOL_NUMBERS_ON_PROJECT_VERSION } else { prev }
}

/// The version a save writes: `below` (the version of every other step), or
/// v909 when a tool states a number on a machine.
pub(super) fn written(below: u32, holds_number: bool) -> u32 {
    if holds_number { below.max(TOOL_NUMBERS_ON_PROJECT_VERSION) } else { below }
}

/// The version a loaded file reads as: the v909 step adds one key to the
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
pub(super) fn refusal(tool: &super::ToolDto) -> Option<String> {
    let numbers = &tool.numbers_on;
    if let Some(m) = tool.numbers_moved.iter().find(|m| !crate::tool_numbers::valid(m.from) || !crate::tool_numbers::valid(m.to)) {
        return Some(format!("a changed tool number of '{}' is outside {}", m.setup, crate::tool_numbers::RANGE_TEXT));
    }
    numbers.iter().enumerate().find_map(|(i, n)| {
        if !crate::tool_numbers::valid(n.number) {
            return Some(format!("tool number {} on '{}' is outside {}", n.number, n.machine, crate::tool_numbers::RANGE_TEXT));
        }
        let twice = numbers.iter().take(i).any(|m| m.machine == n.machine);
        twice.then(|| format!("two tool numbers on '{}'", n.machine))
    })
}

// v909 is not the next ladder number (see `max_chip_load_version.rs`).
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v909 reads as the v88 shape: map the step of a tool number on a machine again when PROJECT_VERSION moves"
);
