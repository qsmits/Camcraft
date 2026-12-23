//! `SetToolNumberOn`: the number of a tool on one machine (flow v2 4.6, D17),
//! or its own number again; [`SetToolNumberOn::all`] writes the own number and
//! the ones of several machines in one step, judged as they stand together.
//! Undoable: the inverse writes the previous numbers.
//! Provenance: our own command, in the shape of `SetToolNumber`.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::schema::ToolDef;
use crate::tool_numbers_moved::Moves;
use crate::{model, tool_numbers, tool_numbers_on};

/// The own number of a tool and the ones stated for machines.
type Numbers = (Option<u32>, Vec<(String, u32)>);

pub struct SetToolNumberOn {
    tool: String,
    prev: Numbers,
    next: Numbers,
    /// A typed number answers the question about a changed one there.
    answered: Moves,
}

impl SetToolNumberOn {
    /// `number`: `Some(n)` on the machine `path`; `None` follows the tool's own
    /// number there again.
    ///
    /// # Errors
    /// Those of [`Self::all`].
    pub fn new(world: &World, tool: &str, path: &str, number: Option<u32>) -> Result<Self, CommandError> {
        Self::all(world, tool, None, &[(path.to_owned(), number)])
    }

    /// The tool's own number (`None`: it stays) and its numbers on machines,
    /// in one step. The numbers are judged as they are after all of it.
    ///
    /// # Errors
    /// By name: a name that is no tool, a machine that no setup mounts (only a
    /// number that is stated there can be cleared), a number out of range,
    /// reserved on a machine or taken there by another tool, and a change that
    /// changes nothing.
    pub fn all(world: &World, tool: &str, own: Option<u32>, on: &[(String, Option<u32>)]) -> Result<Self, CommandError> {
        let refuse = |why: String| CommandError::Invalid(why);
        let entity = model::find_by_name(world, tool).ok_or_else(|| CommandError::NotFound(tool.to_owned()))?;
        let def = model::tool_of(world, &entity).ok_or_else(|| refuse(format!("'{tool}' is not a tool")))?;
        let machines = tool_numbers_on::machines(world);
        let prev: Numbers = (model::tool_number_of(world, &entity), tool_numbers_on::stated(world, &entity));
        let mut next = prev.clone();
        if own.is_some() {
            next.0 = own;
        }
        for (path, number) in on {
            let stated = next.1.iter().any(|(p, _)| p == path);
            if !machines.iter().any(|(p, _)| p == path) && (number.is_some() || !stated) {
                return Err(refuse(format!("no setup of the document is on the machine '{path}'")));
            }
            // One that is stated already keeps its place, so the same number
            // again is no change.
            match (next.1.iter_mut().find(|(p, _)| p == path), number) {
                (Some(there), Some(n)) => there.1 = *n,
                (_, None) => next.1.retain(|(p, _)| p != path),
                (None, Some(n)) => next.1.push((path.clone(), *n)),
            }
        }
        let typed: Vec<&str> = on.iter().filter(|(_, n)| n.is_some()).map(|(p, _)| p.as_str()).collect();
        let answered = Moves::answered(world, tool, &typed);
        if next == prev && answered.is_empty() {
            let there = on.first().and_then(|(path, _)| machines.iter().find(|(p, _)| p == path)).map_or_else(String::new, |(_, m)| format!(" on {m}"));
            return Err(refuse(format!("'{tool}' already has that tool number{there}")));
        }
        for n in own.iter().chain(on.iter().filter_map(|(_, n)| n.as_ref())) {
            if !tool_numbers::valid(*n) {
                return Err(refuse(format!("tool number {n} is out of range - tool numbers run {}", tool_numbers::RANGE_TEXT)));
            }
        }
        if let Some(other) = own.filter(|n| prev.0 != Some(*n)).and_then(|n| super::tool_number::own_taken(world, tool, n)) {
            return Err(refuse(format!("tool number {} is already '{other}''s", own.unwrap_or_default())));
        }
        let used = tool_numbers_on::paths_of(world, tool);
        let own_now = next.0.or_else(|| tool_numbers::number_of(world, tool));
        for (path, machine) in &machines {
            let named = on.iter().any(|(p, _)| p == path);
            let stated = next.1.iter().find(|(p, _)| p == path).map(|(_, n)| *n);
            // The own number is judged on each machine that states none, where
            // the tool can stand.
            let follows = own.is_some() && stated.is_none() && (used.is_empty() || used.contains(path));
            if !named && !follows {
                continue;
            }
            let Some(n) = stated.or(own_now) else {
                return Err(refuse(format!("tool '{tool}' has no tool number of its own")));
            };
            if let Some(m) = mounted(world, path) {
                crate::tool_reservations::on_machine(&m, tool, def.kind, n).map_err(refuse)?;
            }
            if let Some(other) = tool_numbers_on::owner(world, path, n, tool).map_err(refuse)? {
                return Err(refuse(format!("tool number {n} is already '{other}''s on {machine}")));
            }
        }
        Ok(Self { tool: tool.to_owned(), prev, next, answered })
    }

    fn write(&self, world: &World, (own, on): &Numbers) {
        let Some(entity) = model::find_by_name(world, &self.tool) else { return };
        if self.prev.0 != self.next.0
            && let Some(tool) = model::tool_of(world, &entity)
        {
            entity.entity_view(world).set(ToolDef { tool, number: *own });
        }
        tool_numbers_on::land(world, &entity, on.clone());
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
        self.answered.apply(world);
    }

    fn invert(&self, world: &World) {
        self.write(world, &self.prev);
        self.answered.invert(world);
    }
}
