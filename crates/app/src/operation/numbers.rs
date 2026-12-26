//! The speed, the feeds and the steps of an operation for its tool, material
//! and machine as they are now. The one place that calculates them; every door
//! (a new operation, another tool, another material, another setup, a paste, a
//! typed speed, an edit of the tool or the machine) asks it.
//!
//! - [`own`]: the numbers that nobody typed. The feed of the tool for the
//!   material, a quarter of it down; under a typed speed the feed per tooth of
//!   the tool at that speed. Never a stored number, and never compared with one.
//! - [`land`]: the same, and the typed numbers from what they mean (`intents`): a
//!   typed speed keeps its surface speed, a typed feed its feed per tooth, and none
//!   goes above the number that the last landed change left.
//! - Another machine alone changes nothing: the post names what is over (#1241), and
//!   Generate takes the numbers that nobody typed for it ([`to_generate`]).
//! - A feed that is made from another one is rounded down (`whole_down`).
//! - Each feed is held to the machine: across to X and Y, down to Z.
//! - A Drill and a Thread never get more than their tool states: the post
//!   refuses more (`feed_rating`).
//!
//! Provenance: our own law; Vc = pi D n and F = fz z n of any machining handbook.

use flecs_ecs::prelude::World;

use super::OpParams;
use super::cut_feeds::{each_feed, feeds, main_feed};
use super::feed_hold::FeedHold;
use super::intents::{SPEED, feed_now, speed_now, typed_feeds};
pub(crate) use super::intents::{fill, is_given, key, landed, settle};
use super::origins::{self, Number, NumberOrigins, Origin, Value};
use crate::machining2d::Lead;
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::commands::tool::clamp::whole_down;
use crate::{chip_pair, cutting, cutting_rows, posting};

/// What the numbers of an operation are made for.
#[derive(Clone, Copy)]
pub(crate) struct Cut<'a> {
    pub name: &'a str,
    pub tool: &'a Tool,
    pub material: Option<WorkMaterial>,
    /// The material of the document: the running feed of the tool follows it
    /// (#2724).
    pub document: Option<WorkMaterial>,
    pub hold: FeedHold,
}

pub(crate) fn usable(v: f64) -> Option<f64> {
    (v.is_finite() && v > 0.0).then_some(v)
}

/// A kind whose feed is the one that its tool states (#2598).
fn is_rated(p: &OpParams) -> bool {
    matches!(p, OpParams::Drill { .. } | OpParams::Thread { .. })
}

impl<'a> Cut<'a> {
    /// `tool`, named `name`, on `setup` as the document is now.
    pub(crate) fn of(world: &World, setup: Option<&str>, name: &'a str, tool: &'a Tool) -> Self {
        Self { name, tool, material: crate::stock_material::in_force(world, setup), document: cutting::material_of(world), hold: FeedHold::of(world, setup) }
    }

    /// The speed of the tool for the material: its row, else its own.
    pub(crate) fn tool_speed(&self) -> Option<f64> {
        cutting_rows::row_in(self.tool, self.material).and_then(|r| usable(r.rpm)).or_else(|| usable(self.tool.rpm))
    }

    /// The speed that runs: the `typed` one, else that of the tool, at most
    /// the maximum of the spindle.
    pub(crate) fn speed(&self, typed: Option<f64>) -> Option<f64> {
        typed.and_then(usable).or_else(|| self.tool_speed().map(|s| self.hold.spindle.map_or(s, |top| s.min(top))))
    }

    /// Does the tool state a feed for the kind of `p`?
    pub(crate) fn states_a_feed(&self, p: &OpParams) -> bool {
        if is_rated(p) { self.rated().is_some() } else { super::tool_seed::proposed_feed(self.tool, self.material).is_some() }
    }

    /// The most that a Drill and a Thread get.
    pub(super) fn rating(&self, p: &OpParams) -> Option<f64> {
        self.rated().filter(|_| is_rated(p))
    }

    /// The feed that the post judges a Drill and a Thread by.
    fn rated(&self) -> Option<f64> {
        super::feed_rating::rated_feed(self.tool, self.material, self.document)
    }
}

/// The numbers that the tool gives, at a speed that the spindle runs.
fn take(p: &mut OpParams, cut: &Cut<'_>) {
    let tool = &*cut.hold.tool(cut.tool);
    super::tool_seed::seed_from_tool(p, tool, cut.material);
    cutting_rows::seed_into(p, tool, cut.material);
    super::feed_rating::seed_into(p, tool, cut.material, cut.document);
    super::tool_seed::fit_steps(p, tool);
}

/// The numbers of a new operation.
pub(super) fn seed(p: &mut OpParams, cut: &Cut<'_>) {
    take(p, cut);
    cut.hold.axes(p);
}

/// `params` with every number that the tool gives: what stands there when
/// nobody typed any. `speed`: the one that the operation states. A Face in one
/// level and a lead that is no arc stay so.
#[must_use]
pub(crate) fn own(params: &OpParams, speed: Option<f64>, cut: &Cut<'_>) -> OpParams {
    let mut q = params.clone();
    let start = super::seed_params(params.kind().ordinal());
    // From the start values of the kind: a feed or a step that the row of
    // another tool or material gave is taken back.
    for n in [Number::Feed, Number::Plunge, Number::Stepover, Number::Stepdown] {
        origins::put(&mut q, n, &start);
    }
    let at = speed.and_then(usable).zip(cut.tool_speed()).map(|(s, its)| s / its);
    // The feed of the typed speed is held below, not that of the tool's speed.
    take(&mut q, &Cut { hold: if at.is_some() { FeedHold::default() } else { cut.hold }, ..*cut });
    if let Some(k) = at {
        let feed = origins::number(&q, Number::Feed);
        for n in [Number::Feed, Number::Plunge] {
            // The share of the feed before it is a whole number: one rounding.
            let its = if n == Number::Plunge && !is_rated(&q) { feed.map(|f| f * super::tool_seed::PLUNGE_SHARE) } else { origins::number(&q, n) };
            if let Some(v) = its {
                let v = rated(whole_down(v * k), &q, cut);
                origins::set(&mut q, n, v);
            }
        }
    }
    cut.hold.axes(&mut q);
    if matches!(params, OpParams::Face { stepdown: None, .. }) {
        origins::put(&mut q, Number::Stepdown, params);
    }
    if !matches!(origins::read(params).of(Number::Lead), Some(Value::Shape(Lead::Arc { .. }))) {
        origins::put(&mut q, Number::Lead, params);
    }
    q
}

/// `f`, and for a Drill and a Thread at most what the tool states.
fn rated(f: f64, p: &OpParams, cut: &Cut<'_>) -> f64 {
    cut.rating(p).map_or(f, |top| f.min(top))
}

/// The numbers of `op` that nobody typed, for `cut`; each typed one stays.
#[must_use]
pub(crate) fn given(op: &Operation, cut: &Cut<'_>) -> OpParams {
    let its = own(&op.params, op.spindle_rpm, cut);
    let mut p = op.params.clone();
    for n in origins::read(&op.params).numbers().filter(|n| op.origins.of(*n) == Origin::Given) {
        origins::put(&mut p, n, &its);
    }
    p
}

/// After an edit from `before` to `next` that the user made: what he typed stands as it
/// is, and under another speed each other feed goes with it.
#[must_use]
pub(crate) fn after_edit(world: &World, before: &Operation, mut next: Operation) -> Operation {
    let Some(tool) = tool_of(world, &next.tool) else { return next };
    let cut = Cut::of(world, next.setup.as_deref(), "", &tool);
    let stood = feeds(&before.params);
    let fresh: Vec<&str> = feeds(&next.params).into_iter().filter(|(what, v)| !stood.iter().any(|(w, was)| w == what && origins::close(*was, *v))).map(|(what, _)| what).collect();
    let retimed = before.spindle_rpm != next.spindle_rpm;
    if retimed || !fresh.is_empty() {
        let mut was = before.clone();
        fill(&mut was, &cut);
        for (what, _) in &stood {
            let old = next.origins.intent(&key(what)).is_none() && !fresh.contains(what) && !is_given(&next, what);
            if let Some(i) = was.origins.intent(&key(what)).filter(|_| old) {
                next.origins.intend(&key(what), i.clone());
            }
        }
    }
    if retimed || before.params.kind() != next.params.kind() {
        let mut params = given(&next, &cut);
        if let Some(rpm) = cut.speed(next.spindle_rpm) {
            each_feed(&mut params, |what, f| {
                if let Some(i) = next.origins.intent(&key(what)).filter(|_| !fresh.contains(&what) && !is_given(&next, what)) {
                    *f = feed_now(i, what, &next.params, rpm, &cut).now;
                }
            });
        }
        if params != next.params {
            (next.params, next.stamp) = (params, None);
        }
    }
    settle(&mut next, &cut);
    next
}

fn tool_of(world: &World, name: &str) -> Option<Tool> {
    crate::model::find_by_name(world, name).and_then(|e| crate::model::tool_of(world, &e))
}

/// `op` after a door of the user: each typed number has what it means.
#[must_use]
pub(crate) fn settled(world: &World, mut op: Operation) -> Operation {
    if let Some(tool) = tool_of(world, &op.tool) {
        let cut = Cut::of(world, op.setup.as_deref(), "", &tool);
        settle(&mut op, &cut);
    }
    op
}

/// `op` as Generate takes it: the numbers that nobody typed are those of the machine
/// of now.
#[must_use]
pub(crate) fn to_generate(world: &World, op: &Operation) -> Operation {
    let Some(tool) = tool_of(world, &op.tool).filter(|_| !op.origins.is_empty()) else { return op.clone() };
    Operation { params: given(op, &Cut::of(world, op.setup.as_deref(), &op.tool, &tool)), ..op.clone() }
}

/// What the numbers of an operation are made for but the machine, for "did it
/// change?".
#[derive(PartialEq)]
pub(crate) struct Inputs {
    material: (Option<WorkMaterial>, Option<WorkMaterial>),
    /// The tool with everything that gives no number left out.
    tool: Tool,
}

impl Inputs {
    pub(crate) fn of(cut: &Cut<'_>) -> Self {
        let plain = Tool { material_group: String::new(), shank_d: 0.0, shank_len: 0.0, holder_d: 0.0, holder_len: 0.0, ..cut.tool.clone() };
        Self {
            material: (cut.material, cut.document),
            tool: plain,
        }
    }
}

/// Why a typed feed is not the one of its feed per tooth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Limit {
    /// The number that was typed, or that the last landed change left.
    Typed,
    /// What the tool of a Drill or a Thread states.
    Rating,
    Machine,
    /// The chip table of the new tool: its own feed per tooth is taken.
    Chip,
}

/// One typed feed after a change.
#[derive(Clone, Debug)]
pub(crate) struct Moved {
    pub what: &'static str,
    /// The feed per revolution that was typed.
    pub per: f64,
    /// The feed that keeps the feed per tooth.
    pub wanted: f64,
    pub now: f64,
    pub limit: Option<Limit>,
    pub edges: (f64, f64),
}

/// A typed speed after a change; `per`: rpm x diameter.
#[derive(Clone, Debug)]
pub(crate) struct MovedSpeed {
    pub per: f64,
    pub wanted: f64,
    pub now: f64,
}

/// An operation after a change of what its numbers are made for.
pub(crate) struct Changed {
    pub params: OpParams,
    pub spindle_rpm: Option<f64>,
    pub origins: NumberOrigins,
    pub speed: Option<MovedSpeed>,
    pub feeds: Vec<Moved>,
}

/// `op` for `to`. `from`: what stood until now, for a number of a project of before.
#[must_use]
pub(crate) fn land(op: &Operation, from: Option<&Cut<'_>>, to: &Cut<'_>) -> Changed {
    let mut op = op.clone();
    if let Some(from) = from {
        fill(&mut op, from);
    }
    let mut out = Changed { params: op.params.clone(), spindle_rpm: op.spindle_rpm, origins: op.origins.clone(), speed: None, feeds: Vec::new() };
    if !posting::spins_spindle(to.tool.kind) {
        out.spindle_rpm = None;
    }
    // A tapping cycle feeds at pitch x speed, and turning feeds for each revolution.
    let synced = posting::feed_depends_on_spindle(&op.params, Some(to.tool.kind));
    let speed = op.origins.intent(SPEED).filter(|_| out.spindle_rpm.is_some() && !synced && !feeds(&op.params).is_empty());
    if let Some((per, (wanted, now))) = speed.and_then(|i| Some((i.per, speed_now(i, to)?))) {
        out.spindle_rpm = Some(now);
        out.speed = Some(MovedSpeed { per, wanted, now });
    }
    out.params = given(&Operation { spindle_rpm: out.spindle_rpm, ..op.clone() }, to);
    let Some(rpm) = to.speed(out.spindle_rpm) else { return out };
    for (what, _) in typed_feeds(&op, to) {
        if let Some(i) = op.origins.intent(&key(what)) {
            let f = feed_now(i, what, &op.params, rpm, to);
            out.origins.intend(&key(what), origins::Intent { fell: None, ..i.clone() });
            out.feeds.push(Moved { what, per: i.per, wanted: f.wanted, now: f.now, limit: f.limit, edges: f.edges });
        }
    }
    if from.is_some_and(|from| from.name != to.name) {
        hold_to_the_table(&op, to, rpm, &mut out);
    }
    let moved = std::mem::take(&mut out.feeds);
    each_feed(&mut out.params, |what, f| {
        if let Some(m) = moved.iter().find(|m| m.what == what) {
            *f = m.now;
        }
    });
    out.feeds = moved;
    out
}

/// The chip table of another tool. Each typed feed is judged by itself (the others at a
/// crawl): one that is over the table gives way to the own feed of the tool, never to a
/// higher one. With the main feed the others that belong to it give way too.
fn hold_to_the_table(op: &Operation, to: &Cut<'_>, speed: f64, out: &mut Changed) {
    let main = main_feed(&op.params);
    let own_feeds = feeds(&own(&op.params, out.spindle_rpm, to));
    let over = |m: &Moved| {
        let mut params = out.params.clone();
        each_feed(&mut params, |what, f| *f = if what == m.what { m.now } else { f.min(1.0) });
        let trial = Operation { tool: to.name.to_owned(), params, spindle_rpm: out.spindle_rpm, ..op.clone() };
        chip_pair::factor_in(to.material, &trial, to.tool, speed).is_some()
    };
    let main_over = out.feeds.iter().any(|m| m.what == main && over(m));
    let gives: Vec<bool> = out.feeds.iter().map(|m| main_over || over(m)).collect();
    let its = |what: &str| own_feeds.iter().find(|(w, _)| *w == what);
    for (m, _) in out.feeds.iter_mut().zip(gives).filter(|(_, gives)| *gives) {
        // A feed that no tool states takes that of the main feed.
        let stated = if matches!(m.what, "feed" | "plunge feed") { its(m.what) } else { its(main) };
        if let Some((_, top)) = stated.filter(|(_, top)| m.now > *top) {
            (m.now, m.limit) = (*top, Some(Limit::Chip));
            if let Some(i) = out.origins.intent(&key(m.what)).cloned() {
                out.origins.intend(&key(m.what), origins::Intent { fell: Some(m.now / speed), ..i });
            }
        }
    }
}
