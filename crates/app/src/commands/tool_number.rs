//! SetToolNumber: give a tool its controller number (#221, #2442).
//!
//! The number is what the post writes as `T..` / `H..`, matching the
//! machine's tool table. The command writes only `ToolDef::number` and its
//! inverse writes the previous value back, so a renumber is undoable and a
//! document change like any other. Provenance: our own command, mirroring
//! `ChangeTool`'s shape; specced from issue #221 and #2442.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::schema::ToolDef;
use crate::tool_numbers;

pub struct SetToolNumber {
    name: String,
    prev: Option<u32>,
    next: u32,
}

fn machines_of(world: &World, tool: &str) -> Vec<(String, Option<crate::machine::Machine>)> {
    let mut out = Vec::new();
    for (_, e) in model::named_entities(world) {
        let Some(op) = model::operation_of(world, &e) else {
            continue;
        };
        if op.tool != tool {
            continue;
        }
        let here = crate::setup::effective(world, op.setup.as_deref());
        let machine = crate::setup_mount::machine_of(world, here.as_deref());
        if !out.contains(&machine) {
            out.push(machine);
        }
    }
    out
}

fn exclusive_different_machines(world: &World, a: &str, b: &str) -> bool {
    let ma = machines_of(world, a);
    let mb = machines_of(world, b);
    !ma.is_empty() && !mb.is_empty() && ma.iter().all(|m| !mb.contains(m))
}

/// The other tool that has `n` as its own number, unless the two run on
/// separate machines.
pub(super) fn own_taken(world: &World, name: &str, n: u32) -> Option<String> {
    model::named_entities(world)
        .into_iter()
        .find(|(other, e)| other != name && model::tool_number_of(world, e) == Some(n) && !exclusive_different_machines(world, name, other))
        .map(|(other, _)| other)
}

impl SetToolNumber {
    /// Set `name`'s number to `next`. Refused: `None` (tools always carry a
    /// stable number, #2442), an unknown or non-tool name, a number outside
    /// 1-99999, a number another tool already has on the same machine (or
    /// when either tool has not been placed on distinct machines), and a no-op.
    pub fn new(world: &World, name: &str, next: Option<u32>) -> Result<Self, CommandError> {
        let Some(entity) = model::find_by_name(world, name) else {
            return Err(CommandError::NotFound(name.to_string()));
        };
        if model::tool_of(world, &entity).is_none() {
            return Err(CommandError::Invalid(format!("'{name}' is not a tool")));
        }
        let Some(n) = next else {
            return Err(CommandError::Invalid(format!(
                "tool '{name}' must keep a tool number - tool numbers run {}",
                tool_numbers::RANGE_TEXT
            )));
        };
        if !tool_numbers::valid(n) {
            return Err(CommandError::Invalid(format!(
                "tool number {n} is out of range - tool numbers run {}",
                tool_numbers::RANGE_TEXT
            )));
        }
        if let Some(tool) = model::tool_of(world, &entity) {
            crate::tool_reservations::for_tool(world, name, tool.kind, n).map_err(CommandError::Invalid)?;
        }
        if let Some(other) = own_taken(world, name, n) {
            return Err(CommandError::Invalid(format!(
                "tool number {n} is already '{other}''s"
            )));
        }
        // D17: another tool can have the number on one machine only. This tool
        // takes its own number on each machine that states none for it.
        let on = crate::tool_numbers_on::stated(world, &entity);
        let used = crate::tool_numbers_on::paths_of(world, name);
        for (path, machine) in crate::tool_numbers_on::machines(world) {
            if (!used.is_empty() && !used.contains(&path)) || on.iter().any(|(p, _)| *p == path) {
                continue;
            }
            let other = crate::tool_numbers_on::owner(world, &path, n, name).map_err(CommandError::Invalid)?;
            if let Some(other) = other.filter(|o| model::find_by_name(world, o).is_some_and(|e| !crate::tool_numbers_on::stated(world, &e).is_empty())) {
                return Err(CommandError::Invalid(format!("tool number {n} is already '{other}''s on {machine}")));
            }
        }
        let prev = model::tool_number_of(world, &entity);
        if prev == Some(n) {
            return Err(CommandError::Invalid(format!(
                "'{name}' already has that tool number"
            )));
        }
        Ok(Self {
            name: name.to_string(),
            prev,
            next: n,
        })
    }

    /// The number this set writes. Always a number: `new` refuses `None`
    /// (#2442), so a caller's status line needs no "cleared" case (#2517).
    #[must_use]
    pub fn number(&self) -> u32 {
        self.next
    }
}

fn write(world: &World, name: &str, number: Option<u32>) {
    if let Some(entity) = model::find_by_name(world, name)
        && let Some(tool) = model::tool_of(world, &entity)
    {
        entity.entity_view(world).set(ToolDef { tool, number });
    }
}

impl Command for SetToolNumber {
    fn apply(&self, world: &World) {
        write(world, &self.name, Some(self.next));
    }

    fn invert(&self, world: &World) {
        write(world, &self.name, self.prev);
    }
}
