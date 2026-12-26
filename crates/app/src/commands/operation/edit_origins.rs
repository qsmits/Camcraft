//! Edits of an operation's numbers that no user typed: its tool or its
//! material moved them (`operation::origins`).
//! Provenance: our own commands.

use flecs_ecs::prelude::World;

use super::EditOperationParams;
use crate::commands::CommandError;
use crate::model;
use crate::operation::numbers::{self, Changed, Cut};
use crate::operation::origins::{Number, Origin};
use crate::schema::Operation;
use crate::tool_change;
use crate::tools::Tool;

/// An operation's name, and the words on what it kept.
pub(in crate::commands) type Kept = (String, String);

fn with(op: &Operation, changed: Changed) -> Operation {
    let moved = changed.params != op.params || changed.spindle_rpm != op.spindle_rpm;
    Operation { params: changed.params, spindle_rpm: changed.spindle_rpm, origins: changed.origins, stamp: if moved { None } else { op.stamp }, ..op.clone() }
}

/// The material of operation `name` goes from that of `from` to that of `to`:
/// its edit, where a number moves, and the words on what it kept.
pub(in crate::commands) fn follow_material(world: &World, name: &str, op: &Operation, from: &Cut<'_>, to: &Cut<'_>) -> Result<(Option<EditOperationParams>, Option<Kept>), CommandError> {
    let changed = numbers::land(op, Some(from), to);
    let u = crate::units::of(world);
    let mut said: Vec<String> = Vec::new();
    if from.material != to.material {
        said.extend(tool_change::material_words(op, &changed, to, u));
        said.extend(tool_change::unmarked_words(op, &changed, to, u));
    }
    let line = (!said.is_empty()).then(|| (name.to_owned(), said.join(" \u{b7} ")));
    let after = with(op, changed);
    if after == *op {
        return Ok((None, line));
    }
    let mut edit = EditOperationParams::new(world, name, after.params.clone())?;
    edit.next = after;
    Ok((Some(edit), line))
}

fn tool_named(world: &World, name: &str) -> Option<Tool> {
    model::find_by_name(world, name).and_then(|e| model::tool_of(world, &e))
}

/// `op` moved from the setup `before` to its own: another material or another
/// machine is a change of what its numbers are made for.
pub(in crate::commands) fn from_setup(world: &World, op: Operation, before: Option<&str>) -> Operation {
    let Some(tool) = tool_named(world, &op.tool) else { return op };
    let from = Cut::of(world, before, &op.tool, &tool);
    let to = Cut::of(world, op.setup.as_deref(), &op.tool, &tool);
    if numbers::Inputs::of(&from) == numbers::Inputs::of(&to) {
        return op;
    }
    // A machine that does not run it moves no number.
    if !crate::commands::follow::runs(world, &op) {
        return op;
    }
    with(&op, numbers::land(&op, Some(&from), &to))
}

/// `op`, a copy, with its numbers for the setup that it lands in. The copy
/// carries what its typed numbers mean ([`remember`]).
pub(super) fn for_its_setup(world: &World, op: Operation) -> Operation {
    let Some(tool) = tool_named(world, &op.tool) else { return op };
    let to = Cut::of(world, op.setup.as_deref(), &op.tool, &tool);
    let mut next = with(&op, numbers::land(&op, Some(&to), &to));
    numbers::landed(&mut next);
    next
}

/// `op` with what each of its typed numbers means, for a copy that can land in
/// another setup.
#[must_use]
pub fn remember(world: &World, op: &Operation) -> Operation {
    let Some(tool) = tool_named(world, &op.tool) else { return op.clone() };
    let cut = Cut::of(world, op.setup.as_deref(), &op.tool, &tool);
    let mut op = op.clone();
    numbers::fill(&mut op, &cut);
    op
}

impl EditOperationParams {
    pub(in crate::commands) fn changes(&self) -> bool {
        self.next != self.prev
    }

    /// Does it change a number, and not only the record of what was typed?
    pub(in crate::commands) fn moves_a_number(&self) -> bool {
        self.next.params != self.prev.params || self.next.spindle_rpm != self.prev.spindle_rpm
    }

    /// A suggestion stated the numbers `what`: with the row of the tool (`by_tool`) they
    /// are the tool's, else they are typed for the speed that the suggestion gives.
    pub(in crate::commands) fn suggested(mut self, world: &World, by_tool: bool, what: &[(Number, f64)]) -> Self {
        for (n, v) in what {
            crate::operation::origins::set(&mut self.next.params, *n, *v);
            self.next.origins.set(*n, if by_tool { Origin::Given } else { Origin::Typed });
            self.next.origins.drop_intent(n.name());
        }
        if let Some(tool) = tool_named(world, &self.next.tool) {
            let cut = Cut::of(world, self.next.setup.as_deref(), &self.next.tool, &tool);
            numbers::settle(&mut self.next, &cut);
        }
        self
    }
}

/// " - cutting data seeded on 2 operation(s) - Op1: F1200 kept, ...".
pub(in crate::commands) fn said(seeded: &str, kept: &[Kept]) -> String {
    let mut out = if seeded.is_empty() { String::new() } else { format!(" - cutting data seeded on {seeded}") };
    if !kept.is_empty() {
        out.push_str(" - ");
        out.push_str(&kept.iter().map(|(name, words)| format!("{name}: {words}")).collect::<Vec<_>>().join("; "));
    }
    out
}
