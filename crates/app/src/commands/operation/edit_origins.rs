//! Edits of an operation's numbers that no user typed: its tool or its
//! material moved them (`operation::origins`).
//! Provenance: our own commands.

use flecs_ecs::prelude::World;

use super::EditOperationParams;
use crate::commands::CommandError;
use crate::model;
use crate::operation::numbers::{self, Changed, Cut};
use crate::operation::origins::Origin;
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
    let changed = numbers::after_change(op, Some(from), to);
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
    if numbers::Inputs::of(&op, &from) == numbers::Inputs::of(&op, &to) {
        return op;
    }
    // A machine that does not run it moves no number.
    if !crate::commands::follow::runs(world, &op) {
        return Operation { origins: numbers::remembered(&op, &from), ..op };
    }
    with(&op, numbers::after_change(&op, Some(&from), &to))
}

/// `op`, a copy, with its numbers for the setup that it lands in. The copy
/// carries what its typed numbers were made for ([`remember`]).
pub(super) fn for_its_setup(world: &World, op: Operation) -> Operation {
    let Some(tool) = tool_named(world, &op.tool) else { return op };
    let to = Cut::of(world, op.setup.as_deref(), &op.tool, &tool);
    with(&op, numbers::after_change(&op, None, &to))
}

/// `op` with a record of what its typed numbers are made for now, for a copy
/// that can land in another setup.
#[must_use]
pub fn remember(world: &World, op: &Operation) -> Operation {
    let Some(tool) = tool_named(world, &op.tool) else { return op.clone() };
    let cut = Cut::of(world, op.setup.as_deref(), &op.tool, &tool);
    Operation { origins: numbers::remembered(op, &cut), ..op.clone() }
}

impl EditOperationParams {
    pub(in crate::commands) fn changes(&self) -> bool {
        self.next != self.prev
    }

    /// Does it change a number, and not only the record of what was typed?
    pub(in crate::commands) fn moves_a_number(&self) -> bool {
        self.next.params != self.prev.params || self.next.spindle_rpm != self.prev.spindle_rpm
    }

    /// A suggestion moved the speed to `rpm`: each other typed feed goes with it,
    /// and keeps what it was typed for.
    pub(in crate::commands) fn recalling(mut self, cut: &Cut<'_>, rpm: f64) -> Self {
        numbers::recall(&mut self.next, &self.prev, cut, rpm);
        self
    }

    /// The numbers that this edit moves are the tool's, not typed.
    pub(in crate::commands) fn by_tool(mut self) -> Self {
        self.next.origins = self.prev.origins.clone().moved(&self.prev.params, &self.next.params, Origin::Given);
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
