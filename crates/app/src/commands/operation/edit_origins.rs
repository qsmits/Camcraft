//! What a change of the material says of an operation's numbers, a copy of an operation, and
//! the numbers that a suggestion states. The numbers that go down with a tool, a material or
//! a setup are changed in one place, `commands::follow`.
//! Provenance: our own commands.

use flecs_ecs::prelude::World;

use super::{CreateOperation, EditOperationParams};
use crate::commands::CommandError;
use crate::operation::numbers::{self, Cut};
use crate::operation::origins::{Number, Origin};
use crate::schema::Operation;
use crate::tool_change::{self, tool_named};

/// An operation's name, and the words on what it kept.
pub(in crate::commands) type Kept = (String, String);

/// The material of operation `name` goes from that of `from` to that of `to`: does a number
/// move, and the words on what it kept. Refused where the operation cannot have the numbers.
pub(in crate::commands) fn follow_material(world: &World, name: &str, op: &Operation, from: &Cut<'_>, to: &Cut<'_>) -> Result<(bool, Option<Kept>), CommandError> {
    let changed = numbers::follow(op, op, from, to, true, &[]);
    let u = crate::units::of(world);
    let mut said: Vec<String> = Vec::new();
    if from.material != to.material {
        said.extend(tool_change::material_words(op, &changed, to, u));
        said.extend(tool_change::unmarked_words(op, &changed, to, u));
        let now = Operation { params: changed.params.clone(), spindle_rpm: changed.spindle_rpm, ..op.clone() };
        said.extend(crate::operation::feed_hold::gives_more(world, &now, to, u));
    }
    let line = (!said.is_empty()).then(|| (name.to_owned(), said.join(" \u{b7} ")));
    let moves = changed.params != op.params || changed.spindle_rpm != op.spindle_rpm;
    if moves {
        EditOperationParams::new(world, name, changed.params)?;
    }
    Ok((moves, line))
}

/// `op`, a copy, with its numbers for the setup that it lands in; what was typed does not go
/// up ([`remember`]).
pub(super) fn for_its_setup(world: &World, op: Operation) -> Operation {
    let Some(tool) = tool_named(world, &op.tool) else { return op };
    let to = Cut::of_op(world, &op, &op.tool, &tool);
    let changed = numbers::land_copy(&op, &to);
    Operation { params: changed.params, spindle_rpm: changed.spindle_rpm, origins: changed.origins, ..op }
}

/// `op` with what its typed numbers are typed for here, for a copy that can land in another
/// setup.
#[must_use]
pub fn remember(world: &World, op: &Operation) -> Operation {
    let mut op = op.clone();
    if let Some(tool) = tool_named(world, &op.tool) {
        let here = Cut::of_op(world, &op, &op.tool, &tool);
        op.origins = numbers::remembered(&op, &here);
    }
    op
}

impl CreateOperation {
    /// A shipped tool without values for the material: the suggestion.
    pub(super) fn with_the_suggestion(&mut self, world: &World) {
        let next = crate::operation::shipped_start::made(world, self.operation.clone());
        let allowed = next.spindle_rpm.is_none_or(|rpm| super::spindle_gate::validate_spindle_rpm(world, &next.tool, &next.params, rpm).is_ok());
        if allowed && next.spindle_rpm != self.operation.spindle_rpm {
            self.asked = Some(Box::new(std::mem::replace(&mut self.operation, next)));
        }
    }

    /// The user gave the numbers `what` (their names in the file) of the new operation, also
    /// where its tool has the same.
    #[must_use]
    pub(crate) fn stating(mut self, what: &[String]) -> Self {
        if let Some(asked) = self.asked.take() {
            // A feed that is stated keeps the speed that it was stated for: that of the tool.
            if what.iter().any(|w| w == "feed" || (w == "plunge_feed" && matches!(asked.params, crate::operation::OpParams::Drill { .. }))) {
                self.operation = *asked;
            } else {
                crate::operation::origins::copy(&mut self.operation.params, &asked.params, Some(what));
                self.asked = Some(asked);
            }
        }
        for what in what {
            self.operation.origins.state(what);
        }
        self
    }

    /// Each number of the new operation was given: the settings that somebody saved.
    #[must_use]
    pub(super) fn all_stated(mut self) -> Self {
        if let Some(asked) = self.asked.take() {
            self.operation = *asked;
        }
        for n in crate::operation::origins::read(&self.operation.params).numbers() {
            self.operation.origins.set(n, Origin::Typed);
        }
        self
    }

    /// [`Self::all_stated`], from a recipe that was saved in the material `saved`. #9632: one that
    /// was saved with none goes on each stock, and lands there as a copy does.
    #[must_use]
    pub(super) fn from_a_recipe(self, world: &World, saved: Option<crate::tools::WorkMaterial>) -> Self {
        let mut made = self.all_stated();
        let Some(tool) = crate::model::find_by_name(world, &made.operation.tool).and_then(|e| crate::model::tool_of(world, &e)) else { return made };
        let op = made.operation.clone();
        let here = Cut::of_op(world, &op, &op.tool, &tool);
        if here.material != saved {
            let copy = Operation { origins: numbers::remembered(&op, &Cut { material: saved, ..here }), ..op.clone() };
            let changed = numbers::land_copy(&copy, &here);
            made.operation = Operation { params: changed.params, spindle_rpm: changed.spindle_rpm, origins: changed.origins, ..copy };
        }
        made
    }
}

impl EditOperationParams {
    pub(in crate::commands) fn changes(&self) -> bool {
        self.next != self.prev
    }

    /// The user took the speed `rpm` and the feeds of `params` that `stated` names with "Use
    /// suggestion". They are not typed: they follow another material (`Cut::suggests`). A
    /// turning operation follows nothing, so there they are.
    pub(in crate::commands) fn own_suggestion(world: &World, name: &str, params: crate::operation::OpParams, rpm: f64, stated: &[String]) -> Result<Self, CommandError> {
        let mut edit = Self::edit(world, name, params, None, Some(Some(rpm)), false, stated)?;
        if !crate::cutting_turn::css_op(&edit.next.params) {
            for n in [Number::Feed, Number::Plunge].into_iter().filter(|n| stated.iter().any(|w| w == n.name())) {
                edit.next.origins.set(n, Origin::Given);
            }
            edit.next.origins.held_speed = true;
            // What is made from the feed goes with that of the suggestion, not with a row of the tool.
            if let Some(tool) = tool_named(world, &edit.next.tool) {
                let cut = Cut { suggests: true, ..Cut::of_op(world, &edit.next, &edit.next.tool, &tool) };
                let its = numbers::own(&edit.next.params, Some(rpm), &cut);
                for n in [Number::Plunge, Number::Return].into_iter().filter(|n| edit.next.origins.of(*n) == Origin::Given) {
                    crate::operation::origins::put(&mut edit.next.params, n, &its);
                }
            }
        }
        Ok(edit)
    }

    /// A suggestion in the row of the tool stated the numbers `what`: they are the tool's.
    pub(in crate::commands) fn suggested(mut self, what: &[(Number, f64)]) -> Self {
        for (n, v) in what {
            crate::operation::origins::set(&mut self.next.params, *n, *v);
            self.next.origins.set(*n, Origin::Given);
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
