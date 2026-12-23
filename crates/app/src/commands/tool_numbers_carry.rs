//! The two answers to a machine that changes (D17, flow v2 4.6).
//! `CarryToolNumbers`: a copy of a machine takes over the numbers that the
//! tools have on the original. `ConfirmToolNumber`: the user read that a
//! number of a setup changed with its machine. Undoable, pure writes.
//! Provenance: our own commands, in the shape of `SetToolNumberOn`.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::tool_numbers_moved::{self, Moves};
use crate::{model, tool_numbers_on};

/// (tool, the stated numbers before, the ones after).
type Row = (String, Vec<(String, u32)>, Vec<(String, u32)>);

#[derive(Debug)]
pub struct CarryToolNumbers(Vec<Row>);

impl CarryToolNumbers {
    /// Each tool with a number on the machine `from` gets it on `to` too,
    /// unless it has one there. `None` when there is nothing to take over, and
    /// when a setup is on `to` already: its programs have the numbers of `to`,
    /// so the setup that comes to it asks about the change instead.
    #[must_use]
    pub fn new(world: &World, from: &str, to: &str) -> Option<Self> {
        if tool_numbers_on::machines(world).iter().any(|(p, _)| p == to) {
            return None;
        }
        let rows: Vec<Row> = model::named_entities(world)
            .into_iter()
            .filter_map(|(name, e)| {
                let prev = tool_numbers_on::stated(world, &e);
                let (_, n) = prev.iter().find(|(p, _)| p == from)?;
                let next: Vec<(String, u32)> = prev.iter().cloned().chain([(to.to_owned(), *n)]).collect();
                (!prev.iter().any(|(p, _)| p == to)).then_some((name, prev, next))
            })
            .collect();
        (!rows.is_empty()).then_some(Self(rows))
    }
}

impl Command for CarryToolNumbers {
    fn apply(&self, world: &World) {
        for (name, _, next) in &self.0 {
            write(world, name, next);
        }
    }

    fn invert(&self, world: &World) {
        for (name, prev, _) in &self.0 {
            write(world, name, prev);
        }
    }
}

fn write(world: &World, name: &str, numbers: &[(String, u32)]) {
    if let Some(entity) = model::find_by_name(world, name) {
        tool_numbers_on::land(world, &entity, numbers.to_vec());
    }
}

#[derive(Debug)]
pub struct ConfirmToolNumber(Moves);

impl ConfirmToolNumber {
    /// The changed number of `tool` in `setup` (`""`: the implicit one) is right.
    ///
    /// # Errors
    /// By name: an unknown tool, and one without an unconfirmed change there.
    pub fn new(world: &World, tool: &str, setup: &str) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, tool).ok_or_else(|| CommandError::NotFound(tool.to_owned()))?;
        let prev = tool_numbers_moved::records(world, &entity);
        let next: Vec<_> = prev.iter().filter(|m| m.setup != setup).cloned().collect();
        if next == prev {
            return Err(CommandError::Invalid(format!("the number of '{tool}' has no change to confirm there")));
        }
        Ok(Self(Moves::one(tool, prev, next)))
    }
}

impl Command for ConfirmToolNumber {
    fn apply(&self, world: &World) {
        self.0.apply(world);
    }

    fn invert(&self, world: &World) {
        self.0.invert(world);
    }
}
