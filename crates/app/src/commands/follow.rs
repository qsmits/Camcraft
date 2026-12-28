//! What a command changes beside an operation (its tool, its material, its setup) changes
//! the numbers that are made for it. The history runs every command, so this one place
//! sees each door: an edit of the tool, another material, a move to another setup, "Use
//! suggestion" on another operation.
//!
//! A number that nobody typed follows, up and down, and a typed one never goes up
//! (`operation::landing::follow`). What the command itself states of the operation stands
//! as stated. Another machine is such a change too, for what
//! nobody typed.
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
use crate::operation::{OpParams, cut_feeds};
use crate::operation::origins::{Number, Origin};
use crate::operation::feed_hold::FeedHold;
use crate::operation::numbers::{self, Cut, Inputs};
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};

/// An operation, and what its numbers are made for.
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
    /// `None`: a part in the spindle, which takes each kind.
    machine: Option<Kind>,
}

impl Beside {
    fn of(world: &World, setup: Option<&str>, material: Option<WorkMaterial>, document: Option<WorkMaterial>) -> Self {
        Self {
            material,
            document,
            hold: FeedHold::of(world, setup),
            machine: numbers::machine_kind(world, setup),
        }
    }
}

impl Stand {
    fn cut(&self) -> Cut<'_> {
        let Beside { material, document, hold, machine } = self.beside;
        // The limits of a machine that does not run the operation say nothing of it.
        let runs = machine.is_none_or(|kind| self.op.params.kind().info().admits(kind));
        Cut { name: &self.op.tool, tool: &self.tool, material, document, hold: if runs { hold } else { FeedHold::default() }, suggests: false }.taken(&self.op)
    }
}

/// Runs before and after each command: one pass over the names, and one reading
/// of each tool and of each setup.
fn stands(world: &World) -> BTreeMap<String, Stand> {
    let named = model::named_entities(world);
    let marked: Vec<(&String, Operation)> = named.iter().filter_map(|(name, e)| Some((name, model::operation_of(world, e)?))).collect();
    let mut tools: BTreeMap<&str, Rc<Tool>> = BTreeMap::new();
    let mut setups: BTreeMap<Option<String>, Beside> = BTreeMap::new();
    if !marked.is_empty() {
        tools.extend(named.iter().filter_map(|(name, e)| Some((name.as_str(), Rc::new(model::tool_of(world, e)?)))));
    }
    let document = crate::cutting::material_of(world);
    let blocks = if marked.is_empty() { Vec::new() } else { crate::stock_material::in_force_each(world) };
    let material = |setup: Option<&str>| match setup.or_else(|| Some(blocks.first()?.0.as_str())) {
        Some(setup) => blocks.iter().find(|(name, _)| name == setup).map_or(document, |(_, m)| *m),
        None => crate::stock_material::in_force(world, None),
    };
    marked
        .into_iter()
        .filter_map(|(name, op)| {
            let tool = Rc::clone(tools.get(op.tool.as_str())?);
            let beside = *setups.entry(op.setup.clone()).or_insert_with(|| Beside::of(world, op.setup.as_deref(), material(op.setup.as_deref()), document));
            Some((name.clone(), Stand { op, tool, beside }))
        })
        .collect()
}

/// `now` with its numbers for what stands beside it now; `None` where nothing moves.
fn followed(was: &Stand, now: &Stand) -> Option<Operation> {
    let (from, to) = (was.cut(), now.cut());
    // Another tool is a change of the operation: its own door made it.
    if was.op.tool != now.op.tool || Inputs::of(&from) == Inputs::of(&to) {
        return None;
    }
    let changed = numbers::follow(&was.op, &now.op, &from, &to, true, &[]);
    let moves = changed.params != now.op.params || changed.spindle_rpm != now.op.spindle_rpm;
    let next = Operation { params: changed.params, spindle_rpm: changed.spindle_rpm, origins: changed.origins, ..now.op.clone() };
    // A mark that its number does not bear out goes too, so a later change does not trust it.
    let changed = moves || next.origins != now.op.origins;
    changed.then_some(if moves { Operation { stamp: None, ..next } } else { next })
}

/// A command with what followed it.
struct WithFollowers {
    command: Box<dyn Command>,
    /// The name, before, after.
    operations: Vec<(String, Operation, Operation)>,
}

/// Apply `command`; what is returned undoes and redoes it with the operations
/// that followed.
///
/// Also what moved, one line for each operation: "Op1 S1500 F120 to S5800 F3000".
pub(super) fn apply(world: &World, command: impl Command + 'static) -> (Box<dyn Command>, Vec<Move>) {
    let before = stands(world);
    command.apply(world);
    let command: Box<dyn Command> = Box::new(command);
    let u = crate::units::of(world);
    let (mut operations, mut said) = (Vec::new(), Vec::new());
    for (name, now) in stands(world) {
        let Some(was) = before.get(&name).filter(|was| was.op.tool == now.op.tool && Inputs::of(&was.cut()) != Inputs::of(&now.cut())) else { continue };
        let next = followed(was, &now);
        // Also where the operation itself stays: the speed of the tool is another one.
        said.extend(moved(world, &name, was, next.as_ref().unwrap_or(&now.op), &now, u));
        operations.extend(next.map(|next| (name, now.op, next)));
    }
    if operations.is_empty() {
        return (command, said);
    }
    set(world, &operations, true);
    (Box::new(WithFollowers { command, operations }), said)
}

/// What the program runs of `next` that it did not of `was`.
fn moved(world: &World, name: &str, was: &Stand, next: &Operation, now: &Stand, u: crate::units::Unit) -> Option<Move> {
    if !crate::posting::spins_spindle(now.tool.kind) {
        return None;
    }
    let from = pair(&was.op.params, was.op.spindle_rpm.or_else(|| was.cut().tool_speed())?, u);
    let to = pair(&next.params, next.spindle_rpm.or_else(|| now.cut().tool_speed())?, u);
    let down = |p: &OpParams| cut_feeds::feeds(p).into_iter().find(|(what, _)| *what == "plunge feed").map(|(_, f)| crate::units::feed(f, u).to_string());
    let plunge = down(&was.op.params).zip(down(&next.params)).filter(|(a, b)| from == to && a != b);
    let typed_feed = was.op.origins.of(main(&was.op.params)) == Origin::Typed;
    (from != to || plunge.is_some()).then(|| Move { name: label(world, name), from, to, plunge, typed_feed, had_path: was.op.stamp.is_some() && next.stamp.is_none() })
}

fn label(world: &World, name: &str) -> String {
    model::find_by_name(world, name).map_or_else(|| name.to_owned(), |e| model::operation_label(world, name, &e))
}

/// The speed and the feed that the program runs, in words: "1500" and "120".
fn pair(p: &OpParams, rpm: f64, u: crate::units::Unit) -> (String, String) {
    let main = cut_feeds::main_feed(p);
    let feed = cut_feeds::feeds(p).into_iter().find(|(what, _)| *what == main).map(|(_, f)| crate::units::feed(f, u).to_string());
    (format!("{rpm:.0}"), feed.unwrap_or_default())
}

fn main(p: &OpParams) -> Number {
    if matches!(p, OpParams::Drill { .. }) { Number::Plunge } else { Number::Feed }
}

/// The label of the operation and "S2400 F600", where the user typed one of the two.
pub(super) fn typed_pair(world: &World, name: &str, op: &Operation, tool: &Tool) -> Option<(String, String)> {
    let speed = op.spindle_rpm.is_some() && !op.origins.held_speed;
    if !(speed || op.origins.of(main(&op.params)) == Origin::Typed) || !crate::posting::spins_spindle(tool.kind) {
        return None;
    }
    let (s, f) = pair(&op.params, crate::posting::posted_rpm_in(world, op, tool), crate::units::of(world));
    Some((label(world, name), format!("S{s} F{f}")))
}

/// An operation whose numbers went with a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    pub name: String,
    /// The speed and the feed that the program runs, before and after.
    pub from: (String, String),
    pub to: (String, String),
    /// The feed straight down, where it moved alone.
    pub plunge: Option<(String, String)>,
    /// The user typed that feed.
    pub typed_feed: bool,
    /// Its path is of the numbers of before, and out of date now.
    pub had_path: bool,
}

impl std::fmt::Display for Move {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some((from, to)) = &self.plunge {
            return write!(f, "{} plunge F{from} to F{to}", self.name);
        }
        write!(f, "{} S{} F{} to S{} F{}", self.name, self.from.0, self.from.1, self.to.0, self.to.1)
    }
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
}
