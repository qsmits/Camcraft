//! What a command changes beside an operation (its tool, its material, its
//! machine, its setup) changes the numbers that are made for it. The history
//! runs every command, so this one place sees each door: an edit of the tool,
//! "Use suggestion" on another operation, another machine, a new stock.
//!
//! The numbers that nobody typed follow (`operation::numbers`). A typed one
//! stays: the post names it where it does not fit. But where the program lowers
//! the speed that posts (a tool that is held to the machine, a suggestion), each
//! typed feed goes down with it. Another machine alone lowers no speed that posts:
//! the post names it, and the path stays fresh (#1241). The operation keeps what it
//! was typed for, so that the next change of its tool or its material counts
//! from that. An operation of a project of before has no marks: it stays.
//!
//! A machine that does not run the operation (a lathe under a pocket) moves
//! nothing: the post names the operation, and the first machine finds it as it
//! was.
//!
//! Where a number moves, the stamp drops: the operation reads out of date, as
//! after an edit. It is one undo step with the command.
//!
//! Provenance: our own command law.

use std::collections::BTreeMap;
use std::rc::Rc;

use flecs_ecs::prelude::World;

use super::Command;
use crate::machine::Kind;
use crate::model;
use crate::operation::feed_hold::FeedHold;
use crate::operation::numbers::{self, Cut, Inputs};
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};

/// An operation with marks, and what its numbers are made for.
struct Stand {
    op: Operation,
    tool: Rc<Tool>,
    beside: Beside,
}

/// What a setup gives to its operations.
#[derive(Clone, Copy)]
struct Beside {
    material: Option<WorkMaterial>,
    document: Option<WorkMaterial>,
    hold: FeedHold,
    machine: Kind,
    in_spindle: bool,
}

impl Beside {
    fn of(world: &World, setup: Option<&str>, document: Option<WorkMaterial>) -> Self {
        Self {
            material: crate::stock_material::in_force(world, setup),
            document,
            hold: FeedHold::of(world, setup),
            machine: crate::machine::kind_of_setup(world, setup),
            in_spindle: crate::part_in_spindle::active(world, setup),
        }
    }

    /// Does the machine run an operation of the kind of `op`?
    fn runs(&self, op: &Operation) -> bool {
        self.in_spindle || op.params.kind().info().admits(self.machine)
    }
}

/// Does the machine of the setup of `op` run it?
pub(super) fn runs(world: &World, op: &Operation) -> bool {
    Beside::of(world, op.setup.as_deref(), None).runs(op)
}

impl Stand {
    fn cut(&self) -> Cut<'_> {
        let Beside { material, document, hold, .. } = self.beside;
        Cut { name: &self.op.tool, tool: &self.tool, material, document, hold }
    }
}

/// Runs before and after each command: one pass over the names, and one reading
/// of each tool and of each setup.
fn stands(world: &World) -> BTreeMap<String, Stand> {
    let named = model::named_entities(world);
    let marked: Vec<(&String, Operation)> = named.iter().filter_map(|(name, e)| Some((name, model::operation_of(world, e).filter(|op| !op.origins.is_empty())?))).collect();
    let mut tools: BTreeMap<&str, Rc<Tool>> = BTreeMap::new();
    let mut setups: BTreeMap<Option<String>, Beside> = BTreeMap::new();
    if !marked.is_empty() {
        tools.extend(named.iter().filter_map(|(name, e)| Some((name.as_str(), Rc::new(model::tool_of(world, e)?)))));
    }
    let document = crate::cutting::material_of(world);
    marked
        .into_iter()
        .filter_map(|(name, op)| {
            let tool = Rc::clone(tools.get(op.tool.as_str())?);
            let beside = *setups.entry(op.setup.clone()).or_insert_with(|| Beside::of(world, op.setup.as_deref(), document));
            Some((name.clone(), Stand { op, tool, beside }))
        })
        .collect()
}

/// `now` with its numbers for what stands beside it now; `None` where nothing
/// moves. `program`: the command lowered the speed by itself.
fn followed(was: &Stand, now: &Stand, program: bool) -> Option<Operation> {
    let (from, to) = (was.cut(), now.cut());
    let (ran, runs) = (was.beside.runs(&was.op), now.beside.runs(&now.op));
    if ran == runs && Inputs::of(&was.op, &from) == Inputs::of(&now.op, &to) {
        return None;
    }
    let mut next = now.op.clone();
    if runs {
        next.params = numbers::given(&now.op, &to);
    }
    // What the command itself changed, its own door has recorded.
    if was.op == now.op && ran {
        next.origins = numbers::remembered(&now.op, &from);
        if runs && program {
            numbers::at_speed(&mut next, &from, &to);
        }
    }
    if next.params != now.op.params {
        next.stamp = None;
    }
    (next != now.op).then_some(next)
}

/// A command with the operations that followed it.
struct WithFollowers {
    command: Box<dyn Command>,
    /// The name, before, after.
    operations: Vec<(String, Operation, Operation)>,
}

/// Apply `command`; what is returned undoes and redoes it with the operations
/// that followed.
pub(super) fn apply(world: &World, command: impl Command + 'static) -> Box<dyn Command> {
    let before = stands(world);
    command.apply(world);
    let command: Box<dyn Command> = Box::new(command);
    if before.is_empty() {
        return command;
    }
    let operations: Vec<_> = stands(world)
        .into_iter()
        .filter_map(|(name, now)| {
            let next = followed(before.get(&name)?, &now, command.lowers_speed(&name))?;
            Some((name, now.op, next))
        })
        .collect();
    if operations.is_empty() {
        return command;
    }
    set(world, &operations, true);
    Box::new(WithFollowers { command, operations })
}

fn set(world: &World, operations: &[(String, Operation, Operation)], after: bool) {
    for (name, was, next) in operations {
        if let Some(e) = model::find_by_name(world, name) {
            e.entity_view(world).set(if after { next.clone() } else { was.clone() });
        }
    }
}

impl Command for WithFollowers {
    fn apply(&self, world: &World) {
        self.command.apply(world);
        set(world, &self.operations, true);
    }

    fn invert(&self, world: &World) {
        set(world, &self.operations, false);
        self.command.invert(world);
    }

    fn undo_refusal(&self) -> Option<&'static str> {
        self.command.undo_refusal()
    }

    fn lowers_speed(&self, operation: &str) -> bool {
        self.command.lowers_speed(operation)
    }
}
