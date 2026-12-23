//! A tool number that a change of the machine changed (D17, flow v2 4.6), by a
//! mount or by an operation that goes to a setup on another machine: the
//! program of the setup says T2 where it said T12, and the control loads
//! another tool when its table was not changed with it. The mount records each
//! such change on the tool, in its own undo step, and the record stands (also
//! in the saved file) until the user confirms it. Without a number stated for
//! a machine no mount changes a number, and nothing is recorded.
//! Provenance: our own design notes (flow v2 4.6, D17).

use flecs_ecs::core::EntityViewGet; // try_get is not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::*;

use crate::setup_mount::{machine_label, machine_of};
use crate::tool_numbers_on::{numbers, stated};
use crate::{model, setup};

/// One change that nobody confirmed: the setup (`""`: the implicit one), the
/// number before the change, and the one after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub setup: String,
    pub from: u32,
    pub to: u32,
}

/// The unconfirmed changes of a tool. Absent without one.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct NumbersMoved(pub Vec<Moved>);

/// The record of the tool `entity`, as it is saved.
#[must_use]
pub fn records(world: &World, entity: &Entity) -> Vec<Moved> {
    entity.entity_view(world).try_get::<&NumbersMoved>(|n| n.0.clone()).unwrap_or_default()
}

/// Write the record of a tool; an empty list takes it away. For the commands
/// and the project loader only.
pub(crate) fn land(world: &World, entity: &Entity, moved: Vec<Moved>) {
    let view = entity.entity_view(world);
    if moved.is_empty() {
        view.remove(NumbersMoved::id());
    } else {
        view.set(NumbersMoved(moved));
    }
}

/// A change that asks for an answer: the tool has the number `to` in the setup
/// now, and an operation of that setup uses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub tool: String,
    pub setup: String,
    pub from: u32,
    pub to: u32,
    /// The name of the machine that the setup is on.
    pub machine: String,
}

/// The changes that nobody confirmed. One that does not stand any more (the
/// number was changed by hand, no operation uses the tool there, the setup is
/// gone) is not in it.
#[must_use]
pub fn pending(world: &World) -> Vec<Pending> {
    let mut out = Vec::new();
    for (tool, entity) in model::named_entities(world) {
        for Moved { setup, from, to } in records(world, &entity) {
            if !setup.is_empty() && !setup::exists(world, &setup) {
                continue;
            }
            let mount = machine_of(world, context(&setup));
            let now = numbers(world, &mount.0).ok().and_then(|all| all.into_iter().find(|(n, _)| *n == tool)).map(|(_, n)| n);
            if now == Some(to) && used(world, &setup).contains(&tool) {
                out.push(Pending { tool: tool.clone(), setup, from, to, machine: machine_label(&mount) });
            }
        }
    }
    out
}

/// The changes of `setups` that nobody confirmed, one line for each, for the
/// warnings of their posted program.
pub(crate) fn post_warnings(world: &World, setups: &[String]) -> Vec<String> {
    let here: Vec<_> = setups.iter().map(|s| setup::effective(world, context(s))).collect();
    let mine = pending(world).into_iter().filter(|p| here.contains(&setup::effective(world, context(&p.setup))));
    mine.map(|Pending { tool, setup, from, to, machine }| {
        let whose = if setup.is_empty() { String::new() } else { format!("{setup}: ") };
        format!("{whose}tool '{tool}' is T{to} in this program and was T{from} before the machine changed: check that it stands at T{to} in the tool table of {machine}")
    })
    .collect()
}

fn context(setup: &str) -> Option<&str> {
    Some(setup).filter(|s| !s.is_empty())
}

/// The tools of the operations of `setup`, each once.
fn used(world: &World, setup: &str) -> Vec<String> {
    let here = setup::effective(world, context(setup));
    let mut out: Vec<String> = Vec::new();
    for (_, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e) else { continue };
        if setup::effective(world, op.setup.as_deref()) == here && !out.contains(&op.tool) {
            out.push(op.tool);
        }
    }
    out
}

/// The setups that follow the document's machine (`""`: a document that names
/// no setup).
pub(crate) fn followers(world: &World) -> Vec<String> {
    let names = setup::names(world);
    let all = if names.is_empty() { vec![String::new()] } else { names };
    all.into_iter().filter(|n| crate::setup_mount::own_machine(world, context(n)).is_none()).collect()
}

/// What a mount changes in the records, for one undo step.
#[derive(Debug, Default)]
pub(crate) struct Moves(Vec<(String, Vec<Moved>, Vec<Moved>)>);

impl Moves {
    /// The changes when `setups` go to the machine `next`, read before the
    /// mount. An unconfirmed change of the setup keeps the number that it
    /// started from.
    pub(crate) fn of_mount(world: &World, setups: &[String], next: &str) -> Self {
        let mut out: Vec<(String, Vec<Moved>, Vec<Moved>)> = Vec::new();
        if model::named_entities(world).iter().all(|(_, e)| stated(world, e).is_empty() && records(world, e).is_empty()) {
            return Self(out);
        }
        // A document whose tools cannot all have a number does not post.
        let Ok(after) = numbers(world, next) else { return Self(out) };
        for setup in setups {
            let Ok(before) = numbers(world, &machine_of(world, context(setup)).0) else { continue };
            for tool in used(world, setup) {
                let of = |all: &[(String, u32)]| all.iter().find(|(n, _)| *n == tool).map(|(_, n)| *n);
                let (Some(from), Some(to), Some(entity)) = (of(&before), of(&after), model::find_by_name(world, &tool)) else { continue };
                if !out.iter().any(|(n, ..)| *n == tool) {
                    let prev = records(world, &entity);
                    out.push((tool.clone(), prev.clone(), prev));
                }
                let Some((_, _, list)) = out.iter_mut().find(|(n, ..)| *n == tool) else { continue };
                let from = list.iter().find(|m| m.setup == *setup && m.to == from).map_or(from, |m| m.from);
                list.retain(|m| m.setup != *setup);
                if from != to {
                    list.push(Moved { setup: setup.clone(), from, to });
                }
            }
        }
        out.retain(|(_, prev, next)| prev != next);
        Self(out)
    }

    /// The change when an operation with `tool` goes from one setup to
    /// another: its number is the one on the machine of `to` then.
    pub(crate) fn of_operation(world: &World, tool: &str, from: Option<&str>, to: Option<&str>) -> Self {
        let at = |ctx: Option<&str>| (setup::effective(world, ctx).unwrap_or_default(), crate::tool_numbers_on::in_setup(world, ctx, tool).ok().flatten());
        let ((left, Some(before)), (here, Some(after))) = (at(from), at(to)) else { return Self::default() };
        let Some(entity) = model::find_by_name(world, tool) else { return Self::default() };
        let prev = records(world, &entity);
        let first = |setup: &str, now: u32| prev.iter().find(|m| m.setup == setup && m.to == now).map(|m| m.from);
        // A question that stands in the new setup stays as it is.
        if left == here || first(&here, after).is_some() {
            return Self::default();
        }
        // The number that the programs had first, also when the two machines
        // have the same changed one.
        let started = first(&left, before).unwrap_or(before);
        let mut next = prev.clone();
        // No question stays behind in a setup where only this operation used it.
        let others = setup::operation_order(world).iter().filter(|(_, e)| {
            model::operation_of(world, e).is_some_and(|op| op.tool == tool && setup::effective(world, op.setup.as_deref()).unwrap_or_default() == left)
        });
        let alone = others.count() <= 1;
        next.retain(|m| m.setup != here && !(alone && m.setup == left));
        if started != after {
            next.push(Moved { setup: here, from: started, to: after });
        }
        if next == prev { Self::default() } else { Self::one(tool, prev, next) }
    }

    /// The user states the number of `tool` on the machines `paths`: a question
    /// about it in a setup on one of them is answered.
    pub(crate) fn answered(world: &World, tool: &str, paths: &[&str]) -> Self {
        let prev = model::find_by_name(world, tool).map(|e| records(world, &e)).unwrap_or_default();
        let on = |m: &&Moved| paths.contains(&machine_of(world, context(&m.setup)).0.as_str());
        let next: Vec<Moved> = prev.iter().filter(|m| !on(m)).cloned().collect();
        if next == prev { Self::default() } else { Self::one(tool, prev, next) }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Change the record of one tool.
    pub(crate) fn one(tool: &str, prev: Vec<Moved>, next: Vec<Moved>) -> Self {
        Self(vec![(tool.to_owned(), prev, next)])
    }

    pub(crate) fn apply(&self, world: &World) {
        self.write(world, |(_, _, next)| next);
    }

    pub(crate) fn invert(&self, world: &World) {
        self.write(world, |(_, prev, _)| prev);
    }

    fn write(&self, world: &World, which: impl Fn(&(String, Vec<Moved>, Vec<Moved>)) -> &Vec<Moved>) {
        for row in &self.0 {
            if let Some(entity) = model::find_by_name(world, &row.0) {
                land(world, &entity, which(row).clone());
            }
        }
    }
}
