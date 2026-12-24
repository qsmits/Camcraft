//! The gate of every door (`super`): `History::execute` runs each command here.
//! Provenance: our own law.

use std::collections::HashMap;

use flecs_ecs::prelude::World;

use super::{At, Reader, settled_at};
use crate::commands::Command;
use crate::model;
use crate::operation::hole_proposal;
use crate::schema::Operation;

/// Each operation of the document with what its numbers depend on, by name.
struct Watch(HashMap<String, (At, Option<f64>, String)>);

impl Watch {
    fn new(world: &World) -> Self {
        let reader = Reader::new(world);
        Self(operations(world).into_iter().filter_map(|(name, op)| At::read(&reader, &op).map(|at| (name, (at, op.spindle_rpm, op.tool)))).collect())
    }

    /// The operations whose tool, material or speed changed since, as they
    /// stand and as they must be. An operation that is new was made for its
    /// tool by the command that made it.
    fn apply_changes(&self, world: &World) -> Vec<(String, Operation, Operation)> {
        let reader = Reader::new(world);
        operations(world)
            .into_iter()
            .filter_map(|(name, op)| {
                let (was, rpm, tool) = self.0.get(&name)?;
                let at = At::read(&reader, &op)?;
                // Link changes already proposed before the command's tool
                // checks. A resize of the same document tool (including a
                // library update) still needs to follow in this undo step.
                let size = |t: &crate::tools::Tool| (t.kind, t.diameter, t.pitch, t.pitch_min, t.thread_hand, t.corner_r);
                let resize = op.tool == *tool && hole_proposal::automatic(&op) && size(&was.tool) != size(&at.tool);
                if !resize && at.same_as(was) && op.spindle_rpm == *rpm {
                    return None;
                }
                let mut next = settled_at(&op, Some(was), &at);
                if resize {
                    hole_proposal::follow(world, &name, &mut next, &at.tool);
                    if next.params != op.params {
                        next.stamp = None;
                    }
                }
                if next == op { return None; }
                // A shared cutter can change several proposals at once.
                // Each later one sees the holes already taken by the first.
                land(world, &name, &next);
                Some((name, op, next))
            })
            .collect()
    }
}

fn operations(world: &World) -> Vec<(String, Operation)> {
    model::named_entities(world).into_iter().filter_map(|(name, e)| model::operation_of(world, &e).map(|op| (name, op))).collect()
}

/// A command and the operations that it moved without saying so: one step.
struct Followed {
    command: Box<dyn Command>,
    operations: Vec<(String, Operation, Operation)>,
}

/// Every door (`History::execute`): run `command`; what it changes of a tool,
/// a material, a setup or a speed, the automatic numbers follow in the same
/// step.
pub(crate) fn execute(world: &World, command: Box<dyn Command>) -> Box<dyn Command> {
    let watch = Watch::new(world);
    command.apply(world);
    let operations = watch.apply_changes(world);
    if operations.is_empty() {
        return command;
    }
    Box::new(Followed { command, operations })
}

fn land(world: &World, name: &str, op: &Operation) {
    if let Some(e) = model::find_by_name(world, name) {
        e.entity_view(world).set(op.clone());
    }
}

impl Followed {
    fn follow(&self, world: &World) {
        for (name, _, next) in &self.operations {
            land(world, name, next);
        }
    }
}

impl Command for Followed {
    fn apply(&self, world: &World) {
        self.command.apply(world);
        self.follow(world);
    }

    fn invert(&self, world: &World) {
        for (name, prev, _) in self.operations.iter().rev() {
            land(world, name, prev);
        }
        self.command.invert(world);
    }

    fn undo_refusal(&self) -> Option<&'static str> {
        self.command.undo_refusal()
    }
}
