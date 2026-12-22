//! `SetToolNumberOn`: the number of a tool on one machine (flow v2 4.6, D17),
//! or its own number again. The tool's own number and its number on the other
//! machines stay as they are. Undoable: the inverse writes the previous list.
//! Provenance: our own command, in the shape of `SetToolNumber`.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::{model, tool_numbers, tool_numbers_on};

pub struct SetToolNumberOn {
    tool: String,
    prev: Vec<(String, u32)>,
    next: Vec<(String, u32)>,
}

impl SetToolNumberOn {
    /// `number`: `Some(n)` on the machine `path`; `None` follows the tool's own
    /// number there again.
    ///
    /// # Errors
    /// By name: a name that is no tool, a machine that no setup mounts, a
    /// number out of range, reserved on that machine or taken there by another
    /// tool, and a change that changes nothing.
    pub fn new(world: &World, tool: &str, path: &str, number: Option<u32>) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, tool).ok_or_else(|| CommandError::NotFound(tool.to_owned()))?;
        let def = model::tool_of(world, &entity).ok_or_else(|| CommandError::Invalid(format!("'{tool}' is not a tool")))?;
        let machines = tool_numbers_on::machines(world);
        let Some((_, machine)) = machines.iter().find(|(p, _)| p == path) else {
            return Err(CommandError::Invalid(format!("no setup of the document is on the machine '{path}'")));
        };
        let prev = tool_numbers_on::stated(world, &entity);
        let mut next = prev.clone();
        next.retain(|(p, _)| p != path);
        next.extend(number.map(|n| (path.to_owned(), n)));
        if next == prev {
            return Err(CommandError::Invalid(format!("'{tool}' already has that tool number on {machine}")));
        }
        // What it posts there from now on: the stated number, or its own.
        let own = tool_numbers::number_of(world, tool);
        let Some(n) = number.or(own) else {
            return Err(CommandError::Invalid(format!("tool '{tool}' has no tool number of its own")));
        };
        if !tool_numbers::valid(n) {
            return Err(CommandError::Invalid(format!("tool number {n} is out of range - tool numbers run {}", tool_numbers::RANGE_TEXT)));
        }
        if let Some(m) = mounted(world, path) {
            crate::tool_reservations::on_machine(&m, tool, def.kind, n).map_err(CommandError::Invalid)?;
        }
        if let Some(other) = tool_numbers_on::owner(world, path, n, tool).map_err(CommandError::Invalid)? {
            return Err(CommandError::Invalid(format!("tool number {n} is already '{other}''s on {machine}")));
        }
        Ok(Self { tool: tool.to_owned(), prev, next })
    }

    fn write(&self, world: &World, numbers: &[(String, u32)]) {
        if let Some(entity) = model::find_by_name(world, &self.tool) {
            tool_numbers_on::land(world, &entity, numbers.to_vec());
        }
    }
}

/// The definition of the machine `path` that a setup mounts.
fn mounted(world: &World, path: &str) -> Option<crate::machine::Machine> {
    let names = crate::setup::names(world);
    let contexts = names.iter().map(|n| Some(n.as_str())).chain(names.is_empty().then_some(None));
    contexts.map(|ctx| crate::setup_mount::machine_of(world, ctx)).find(|m| m.0 == path).and_then(|m| m.1)
}

impl Command for SetToolNumberOn {
    fn apply(&self, world: &World) {
        self.write(world, &self.next);
    }

    fn invert(&self, world: &World) {
        self.write(world, &self.prev);
    }
}
