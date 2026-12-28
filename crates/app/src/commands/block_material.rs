//! #9632: the feeds and the steps of an operation whose material in force changes.
//!
//! The spindle speed is read from the row of that material each time, and nobody states a feed
//! with it. So the numbers only go down here ([`lower`]): each feed to the lowest of the one that
//! stands, the one that the tool's row gives in its place (`reseeded_params`, and `turn_feed` for a
//! turning kind) and the one that keeps the feed per tooth at the new speed; each step to the lower of the first two. A number
//! that somebody typed is never exceeded, and where it lands on a start value of the new material
//! it goes one step under it ([`under`]), so that no later pick takes it for one.
//!
//! The history asks this around each command ([`apply`]), whatever else that command does to the
//! operation, in one undo step with it. The two picks of a material (`SetStockMaterial`,
//! `SetWorkMaterial`) move the operations of the stock that they name by their own law, and ask
//! [`lower`] for each other one ([`after_pick`]). An operation that comes from elsewhere (a paste, a move, a
//! cut recipe) brings the speed at which it stood ([`Stood`]). The list of the doors is in
//! `docs/decisions/9632-one-block-one-material.md`.
//! Provenance: our own command law; F = fz z n of any machining handbook.

use std::collections::HashMap;

use flecs_ecs::prelude::*;

use super::Command;
use crate::operation::OpParams;
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::{cutting, cutting_rows, model, posting, stock_material, turn_feed};

/// The material in force for an operation, and the speed and the edges that it runs with there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stood {
    pub material: Option<WorkMaterial>,
    pub rpm: f64,
    /// The edges that share the feed; 1 for a drill and a tool that states none.
    pub edges: f64,
    /// The speed of the operation itself; `None`: it runs that of the tool.
    pub own: Option<f64>,
}

impl Stood {
    pub(crate) fn at(op: &Operation, tool: &Tool, material: Option<WorkMaterial>) -> Self {
        Self { material, rpm: posting::posted_rpm_at(op, tool, material), edges: edges(&op.params, tool), own: op.spindle_rpm }
    }

    /// `None`: the operation has no tool.
    pub(crate) fn of(world: &World, op: &Operation) -> Option<Self> {
        let tool = tool(world, &op.tool)?;
        Some(Self::at(op, &tool, stock_material::in_force(world, op.setup.as_deref())))
    }

    /// `op` stood here and lands where its setup is now.
    pub(crate) fn land(self, world: &World, op: &mut Operation) {
        let Some(tool) = tool(world, &op.tool) else { return };
        let now = Self::at(op, &tool, stock_material::in_force(world, op.setup.as_deref()));
        if now != self && let Some(params) = lower(&op.params, &op.params, &tool, (self, now), cutting::material_of(world)) {
            (op.params, op.stamp) = (params, None);
        }
    }
}

pub(crate) fn edges(p: &OpParams, tool: &Tool) -> f64 {
    tool.flutes.filter(|z| *z > 0 && !matches!(p, OpParams::Drill { .. })).map_or(1.0, f64::from)
}

fn tool(world: &World, name: &str) -> Option<Tool> {
    model::find_by_name(world, name).and_then(|e| model::tool_of(world, &e))
}

/// `now` with no number above the one of `was`, of the row of the tool for the new material, or
/// (a feed) of the feed per tooth that ran. `None`: `now` is so.
pub(crate) fn lower(was: &OpParams, now: &OpParams, tool: &Tool, (from, to): (Stood, Stood), document: Option<WorkMaterial>) -> Option<OpParams> {
    let mut next = now.clone();
    let mut was = was.clone();
    let mut row = cutting_rows::reseeded_params(now, tool, from.material, to.material, document)
        .or_else(|| turn_feed::on_change(now, tool, (from.material, from.own), (to.material, to.own)))
        .unwrap_or_else(|| now.clone());
    // The edges that pass in a minute.
    let (ran, runs) = (from.rpm * from.edges, to.rpm * to.edges);
    let slower = if ran > 0.0 && runs > 0.0 && runs < ran { runs / ran } else { 1.0 };
    let mut start = crate::operation::KindInfo::ALL.iter().position(|k| k.ty == now.kind()).map_or_else(|| now.clone(), crate::operation::seed_params);
    let start = numbers(&mut start);
    let (was, row) = (numbers(&mut was), numbers(&mut row));
    let mut moved = false;
    for (what, v) in numbers(&mut next) {
        let of = |all: &[(&str, &mut f64)]| all.iter().find(|(name, _)| *name == what).map(|(_, v)| **v);
        let stood = of(&was).unwrap_or(*v);
        let kept = if what.contains("feed") { share(stood, slower) } else { stood };
        let mut lands = v.min(kept).min(of(&row).unwrap_or(*v));
        let is_start = |v: f64, material| {
            let row = cutting_rows::start_value(now, tool, material, what);
            row.is_some_and(|row| [row, of(&start)].into_iter().flatten().any(|s| (s - v).abs() < 1e-9))
        };
        if !is_start(stood, from.material) && is_start(lands, to.material) {
            lands = under(what, lands);
        }
        moved |= lands < *v;
        *v = lands;
    }
    moved.then_some(next)
}

/// The number one step under `v`: 1 mm/min for a feed, and one of the last digit of a step, at most
/// 0.1 mm. `v` where nothing is left.
fn under(what: &str, v: f64) -> f64 {
    if what.contains("feed") {
        let to = (v - 1e-6).floor();
        return if to >= 1.0 { to } else { v };
    }
    let digits = [10.0, 100.0, 1e3, 1e4, 1e5, 1e6];
    digits.into_iter().find(|d| (v * d - (v * d).round()).abs() < 1e-6 && (v * d).round() > 1.0).map_or(v, |d| ((v * d).round() - 1.0) / d)
}

/// The numbers of `op` after a pick that gives it another material. `named`: the pick is for the
/// stock of its own setup, or for the document where that stock states none. Somebody chose the
/// material for this operation then, so its seeds go to the row (`reseeded_params`).
pub(crate) fn after_pick(op: &Operation, tool: &Tool, (from, to): (Option<WorkMaterial>, Option<WorkMaterial>), document: Option<WorkMaterial>, named: bool) -> Option<OpParams> {
    // The pick is not for the material that this one runs on.
    if from == to {
        return None;
    }
    if named {
        return cutting_rows::reseeded_params(&op.params, tool, from, to, document).or_else(|| turn_feed::on_material_change(op, tool, from, to));
    }
    lower(&op.params, &op.params, tool, (Stood::at(op, tool, from), Stood::at(op, tool, to)), document)
}

/// `feed` at `slower` times the speed, rounded down to 1 mm/min as a post writes it. Not under
/// that: it posts as F0.
fn share(feed: f64, slower: f64) -> f64 {
    if slower < 1.0 { (feed * slower + 1e-6).floor().max(feed.min(1.0)) } else { feed }
}

/// The feeds (mm/min) and the steps that `p` states, by name. A 0 ("Auto") states nothing. Not
/// here: a probe, a torch, a jet, a wire and an electrode turn no cutter.
fn numbers(p: &mut OpParams) -> Vec<(&'static str, &mut f64)> {
    let mut out: Vec<(&'static str, &mut f64)> = Vec::new();
    match p {
        OpParams::Contour { feed, plunge_feed, finish_feed, stepdown, links, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed), ("stepdown", stepdown)]);
            out.extend(finish_feed.as_mut().map(|v| ("finish feed", v)));
            out.extend(entry(links));
        }
        OpParams::Finish3D { feed, plunge_feed, boundary_feed, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed)]);
            out.extend(boundary_feed.as_mut().map(|v| ("boundary feed", v)));
        }
        OpParams::TrochoidalSlot { feed, plunge_feed, return_feed, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed), ("return feed", return_feed)]);
        }
        OpParams::Face { feed, plunge_feed, stepdown, stepover, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed), ("stepover", stepover)]);
            out.extend(stepdown.as_mut().map(|v| ("stepdown", v)));
        }
        OpParams::Adaptive2D { feed, plunge_feed, stepdown, stepover, links, troch, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed), ("stepdown", stepdown), ("stepover", stepover)]);
            out.extend(troch.return_feed.as_mut().map(|v| ("return feed", v)));
            out.extend(entry(links));
        }
        OpParams::Drill { feed, plunge_feed, deep_peck, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed)]);
            out.extend(deep_peck.as_mut().and_then(|deep| deep.preposition_feed.as_mut()).map(|v| ("pre-position feed", v)));
        }
        OpParams::Pocket { feed, plunge_feed, stepdown, stepover, links, .. }
        | OpParams::Offset2D { feed, plunge_feed, stepdown, stepover, links, .. }
        | OpParams::Slot { feed, plunge_feed, stepdown, stepover, links, .. }
        | OpParams::Pocket3D { feed, plunge_feed, stepdown, stepover, links, .. }
        | OpParams::MultiAxisRough { feed, plunge_feed, stepdown, stepover, links, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed), ("stepdown", stepdown), ("stepover", stepover)]);
            out.extend(entry(links));
        }
        OpParams::Circular { feed, plunge_feed, links, .. }
        | OpParams::Bore { feed, plunge_feed, links, .. }
        | OpParams::RotaryOffset { feed, plunge_feed, links, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed)]);
            out.extend(entry(links));
        }
        OpParams::Engrave { feed, plunge_feed, .. }
        | OpParams::VCarve { feed, plunge_feed, .. }
        | OpParams::Chamfer2D { feed, plunge_feed, .. }
        | OpParams::Trace { feed, plunge_feed, .. }
        | OpParams::Deburr { feed, plunge_feed, .. }
        | OpParams::MultiAxisDeburr { feed, plunge_feed, .. }
        | OpParams::Contour5D { feed, plunge_feed, .. }
        | OpParams::Parallel5D { feed, plunge_feed, .. }
        | OpParams::Swarf { feed, plunge_feed, .. }
        | OpParams::AdvancedSwarf { feed, plunge_feed, .. }
        | OpParams::RotaryContour { feed, plunge_feed, .. }
        | OpParams::RotaryParallel { feed, plunge_feed, .. }
        | OpParams::RotaryFlow { feed, plunge_feed, .. }
        | OpParams::RotaryGuided { feed, plunge_feed, .. }
        | OpParams::Flow5D { feed, plunge_feed, .. }
        | OpParams::MultiAxisContour { feed, plunge_feed, .. }
        | OpParams::Facing { feed, plunge_feed, .. }
        | OpParams::ProfileRough { feed, plunge_feed, .. }
        | OpParams::ProfileFinish { feed, plunge_feed, .. }
        | OpParams::GrooveRough { feed, plunge_feed, .. }
        | OpParams::GrooveFinish { feed, plunge_feed, .. }
        | OpParams::Part { feed, plunge_feed, .. }
        | OpParams::Chamfering { feed, plunge_feed, .. }
        | OpParams::TaperTurning { feed, plunge_feed, .. }
        | OpParams::MultiPassTurning { feed, plunge_feed, .. }
        | OpParams::FormTurning { feed, plunge_feed, .. }
        | OpParams::BoringTurning { feed, plunge_feed, .. }
        | OpParams::Threading { feed, plunge_feed, .. }
        | OpParams::Thread { feed, plunge_feed, .. } => out.extend([("feed", feed), ("plunge feed", plunge_feed)]),
        OpParams::SlotUndercut(op) => out.extend([("feed", &mut op.feed), ("plunge feed", &mut op.plunge_feed)]),
        // No other arm: a new kind does not compile until it states its feeds here.
        OpParams::Probe { .. }
        | OpParams::PlasmaProfile(_)
        | OpParams::WaterjetProfile(_)
        | OpParams::LaserProfile(_)
        | OpParams::CenterPunch(_)
        | OpParams::WireContour(_)
        | OpParams::SinkerBurn(_)
        | OpParams::SinkerSideBurn(_) => {}
    }
    out
}

fn entry(links: &mut crate::links::Links) -> impl Iterator<Item = (&'static str, &mut f64)> {
    let a = &mut links.approach;
    let up = a.retract_feed.as_mut().map(|v| ("retract feed", v));
    [("ramp entry feed", &mut a.ramp_feed), ("entry plunge feed", &mut a.plunge_feed)].into_iter().filter(|(_, v)| **v > 0.0).chain(up)
}

/// The material in force for each operation.
fn materials(world: &World) -> HashMap<Entity, Option<WorkMaterial>> {
    let setups = stock_material::in_force_each(world);
    let (document, first) = (cutting::material_of(world), setups.first().map_or_else(|| stock_material::in_force(world, None), |s| s.1));
    let mut out = HashMap::new();
    world.each_entity::<&Operation>(|e, op| {
        let of = |s: &String| setups.iter().find(|(n, _)| n == s).map_or(document, |(_, m)| *m);
        out.insert(*e, op.setup.as_ref().map_or(first, of));
    });
    out
}

/// A command with the operations whose numbers went down with it: the name, before, after.
struct WithNumbers {
    command: Box<dyn Command>,
    ops: Vec<(String, Operation, Operation)>,
}

/// Apply `command`; what is returned undoes and redoes it with the numbers of the operations. And
/// the line on them, when some went down.
pub(super) fn apply(world: &World, command: impl Command + 'static) -> (Box<dyn Command>, Option<String>) {
    if command.settles_feeds() {
        command.apply(world);
        return (Box::new(command), None);
    }
    let before = materials(world);
    command.apply(world);
    let mut changed: Vec<String> = materials(world)
        .into_iter()
        .filter(|(e, now)| before.get(e).is_some_and(|was| was != now))
        .filter_map(|(e, _)| model::name_of(world, &e))
        .collect();
    changed.sort();
    let command: Box<dyn Command> = Box::new(command);
    if changed.is_empty() {
        return (command, None);
    }
    // Few commands get here, so only they pay for the numbers of before: back and again, as undo
    // and redo do.
    let read = |name: &String| {
        let op = model::find_by_name(world, name).and_then(|e| model::stored_operation_of(world, &e))?;
        Some((Stood::of(world, &op)?, op))
    };
    command.invert(world);
    let stood: Vec<_> = changed.iter().map(read).collect();
    command.apply(world);
    let document = cutting::material_of(world);
    let mut ops = Vec::new();
    for (name, was) in changed.into_iter().zip(stood) {
        let (Some((from, was)), Some((to, now))) = (was, read(&name)) else { continue };
        let Some(tool) = tool(world, &now.tool) else { continue };
        if let Some(params) = lower(&was.params, &now.params, &tool, (from, to), document) {
            let next = Operation { params, stamp: None, ..now.clone() };
            ops.push((name, now, next));
        }
    }
    if ops.is_empty() {
        return (command, None);
    }
    let said = said(world, &ops);
    let command = WithNumbers { command, ops };
    command.land(world, true);
    (Box::new(command), Some(said))
}

/// "3 operations: lower feeds for Mild steel"; no material where they have more than one.
fn said(world: &World, ops: &[(String, Operation, Operation)]) -> String {
    let mut materials: Vec<_> = ops.iter().map(|(_, _, op)| stock_material::in_force(world, op.setup.as_deref())).collect();
    materials.dedup();
    let of = match materials[..] {
        [Some(m)] => format!(" for {}", m.label()),
        _ => String::new(),
    };
    format!("{} operation{}: lower feeds{of}", ops.len(), if ops.len() == 1 { "" } else { "s" })
}

impl super::History {
    /// The line on the feeds that the last command lowered beside what it is for; one time.
    pub fn take_lowered(&mut self) -> Option<String> {
        self.lowered.take()
    }
}

impl WithNumbers {
    fn land(&self, world: &World, after: bool) {
        for (name, was, next) in &self.ops {
            if let Some(e) = model::find_by_name(world, name) {
                e.entity_view(world).set(if after { next.clone() } else { was.clone() });
            }
        }
    }
}

impl Command for WithNumbers {
    fn apply(&self, world: &World) {
        self.command.apply(world);
        self.land(world, true);
    }

    fn invert(&self, world: &World) {
        self.land(world, false);
        self.command.invert(world);
    }

    fn settles_feeds(&self) -> bool {
        true
    }

    fn undo_refusal(&self) -> Option<&'static str> {
        self.command.undo_refusal()
    }
}

#[cfg(test)]
#[path = "block_material_tests.rs"]
mod tests;
