//! The speed, the feeds and the steps of an operation for its tool, material
//! and machine as they are now. The one place that calculates them; every door
//! (a new operation, another tool, another material, another setup, a paste, a
//! typed speed, an edit of the tool or the machine) asks it.
//!
//! - [`own`]: the numbers that nobody typed. The feed of the tool for the
//!   material, a quarter of it down; under a typed speed the feed per tooth of
//!   the tool at that speed. Never a stored number, and never compared with one.
//! - [`after_change`]: the same, and the typed numbers. A typed speed keeps its
//!   surface speed, a typed feed its feed per tooth, both counted from what the
//!   user typed ([`Stated`]). A typed feed can go down by this. It goes above the
//!   typed number only with another tool, and then not above the own feed of that
//!   tool. So the first tool gives the typed number again.
//! - A change beside the operation (an edit of its tool, another machine) moves
//!   the numbers that nobody typed. A typed one stays, and what it was typed for
//!   is kept ([`remembered`]) for the next change.
//! - Each feed is held to the machine: across to X and Y, down to Z.
//! - A Drill and a Thread never get more than their tool states: the post
//!   refuses more (`feed_rating`).
//!
//! Provenance: our own law; Vc = pi D n and F = fz z n of any machining handbook.

use flecs_ecs::prelude::World;

use super::OpParams;
use super::cut_feeds::{each_feed, feeds, main_feed};
use super::feed_hold::FeedHold;
use super::origins::{self, Number, NumberOrigins, Origin, Stated, Value};
use crate::machining2d::Lead;
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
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

fn whole(v: f64) -> f64 {
    v.round().max(1.0)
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
    for n in [Number::Feed, Number::Plunge] {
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
                let v = rated(whole(v * k), &q, cut);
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
    cut.rated().filter(|_| is_rated(p)).map_or(f, |top| f.min(top))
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

/// After an edit from `before` to `next` that the user made: a number that he
/// typed stands as it is, and under another speed the feeds that nobody typed
/// follow it.
#[must_use]
pub(crate) fn after_edit(world: &World, before: &Operation, mut next: Operation) -> Operation {
    if before.spindle_rpm != next.spindle_rpm {
        next.origins.forget();
    }
    let Some(tool) = crate::model::find_by_name(world, &next.tool).and_then(|e| crate::model::tool_of(world, &e)) else { return next };
    let cut = Cut::of(world, next.setup.as_deref(), &next.tool, &tool);
    if Inputs::of(before, &cut) != Inputs::of(&next, &cut) {
        let params = given(&next, &cut);
        if params != next.params {
            (next.params, next.stamp) = (params, None);
        }
    }
    next
}

/// What the numbers of an operation depend on, for "did it change?".
#[derive(PartialEq)]
pub(crate) struct Inputs {
    speed: Option<f64>,
    kind: usize,
    tops: (Option<f64>, Option<f64>),
    spindle: (Option<f64>, Option<f64>),
    material: (Option<WorkMaterial>, Option<WorkMaterial>),
    /// The tool with everything that gives no number left out.
    tool: Tool,
}

impl Inputs {
    pub(crate) fn of(op: &Operation, cut: &Cut<'_>) -> Self {
        let plain = Tool { material_group: String::new(), shank_d: 0.0, shank_len: 0.0, holder_d: 0.0, holder_len: 0.0, ..cut.tool.clone() };
        Self {
            speed: op.spindle_rpm,
            kind: op.params.kind().ordinal(),
            tops: cut.hold.tops(&op.params),
            spindle: (cut.hold.spindle, cut.hold.slowest),
            material: (cut.material, cut.document),
            tool: plain,
        }
    }
}

/// Why a typed feed is not the one of its feed per tooth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Limit {
    /// The typed number, or the own feed of another tool.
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
    pub typed: Stated,
    /// The feed that keeps the feed per tooth.
    pub wanted: f64,
    pub now: f64,
    pub limit: Option<Limit>,
    /// The edges that share the feed now and when it was typed (1: per
    /// revolution).
    pub edges: (f64, f64),
}

/// A typed speed after a change.
#[derive(Clone, Debug)]
pub(crate) struct MovedSpeed {
    pub typed: Stated,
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

fn edges(p: &OpParams, was: u32, now: Option<u32>) -> (f64, f64) {
    match now {
        Some(now) if now > 0 && was > 0 && !matches!(p, OpParams::Drill { .. }) => (f64::from(now), f64::from(was)),
        _ => (1.0, 1.0),
    }
}

/// `op` for `to`. `from`: what its numbers were made for until now; without it
/// a typed number that no record speaks for stays as it is.
#[must_use]
pub(crate) fn after_change(op: &Operation, from: Option<&Cut<'_>>, to: &Cut<'_>) -> Changed {
    let mut out = Changed { params: op.params.clone(), spindle_rpm: op.spindle_rpm, origins: op.origins.clone(), speed: None, feeds: Vec::new() };
    let was = feeds(&op.params);
    let spins = posting::spins_spindle(to.tool.kind);
    if !spins {
        out.spindle_rpm = None;
    }
    // The feed of a tapping cycle is pitch x speed, and turning feeds for each
    // revolution.
    let synced = posting::feed_depends_on_spindle(&op.params, Some(to.tool.kind));
    let moves = spins && !was.is_empty();
    let stated = |what: &str, value: f64| op.origins.stated(what, value).cloned().or_else(|| typed_for(op, from?, value));
    if let Some((typed, d)) = op.spindle_rpm.filter(|_| moves && !synced).and_then(|s| stated(SPEED, s)).zip(usable(to.tool.diameter)) {
        let wanted = if origins::close(typed.diameter, d) { typed.value } else { whole(typed.value * typed.diameter / d) };
        let low = to.hold.slowest.map_or(wanted, |lo| wanted.max(lo));
        let now = to.hold.spindle.map_or(low, |hi| low.min(hi));
        out.spindle_rpm = Some(now);
        record(&mut out.origins, SPEED, &typed, now, to, Some(now));
        out.speed = Some(MovedSpeed { typed, wanted, now });
    }
    let at = Operation { spindle_rpm: out.spindle_rpm, ..op.clone() };
    out.params = given(&at, to);
    let Some(speed) = to.speed(out.spindle_rpm).filter(|_| moves) else { return out };
    let own_feeds = feeds(&own(&op.params, out.spindle_rpm, to));
    let its = |what: &str| own_feeds.iter().find(|(w, _)| *w == what).map(|(_, v)| *v);
    let mark = |what: &str| match what {
        "feed" => op.origins.of(Number::Feed),
        "plunge feed" => op.origins.of(Number::Plunge),
        _ => Origin::Typed,
    };
    let (across, down) = to.hold.tops(&op.params);
    for (what, value) in was.iter().copied().filter(|(what, _)| mark(what) != Origin::Given) {
        let Some(typed) = stated(&key(what), value) else { continue };
        if synced {
            // A tapping cycle does not run it: it waits for the next tool.
            record(&mut out.origins, &key(what), &typed, value, to, None);
            continue;
        }
        let edges = edges(&op.params, typed.flutes, to.tool.flutes);
        let k = (edges.0 * speed) / (edges.1 * typed.rpm);
        let wanted = if (k - 1.0).abs() < 1e-9 { typed.value } else { whole(typed.value * k) };
        let other = typed.tool != to.name;
        let its = its(what).filter(|_| other && to.states_a_feed(&op.params));
        let mut now = wanted;
        let mut limit = None;
        let axis = match what {
            "plunge feed" | "entry plunge feed" => down,
            // A ramp goes across and down.
            "ramp entry feed" => across.into_iter().chain(down).reduce(f64::min),
            _ => across,
        };
        let tops = [
            (Limit::Typed, Some(its.map_or(typed.value, |v| v.max(typed.value)))),
            (Limit::Rating, to.rated().filter(|_| is_rated(&op.params))),
            (Limit::Machine, axis),
        ];
        for (why, top) in tops {
            if let Some(top) = top.filter(|t| now > *t) {
                (now, limit) = (top, Some(why));
            }
        }
        out.feeds.push(Moved { what, typed, wanted, now, limit, edges });
    }
    hold_to_the_table(op, to, speed, &mut out, &own_feeds);
    let moved = std::mem::take(&mut out.feeds);
    each_feed(&mut out.params, |what, f| {
        if let Some(m) = moved.iter().find(|m| m.what == what) {
            *f = m.now;
        }
    });
    for m in &moved {
        match m.what {
            "feed" => out.origins.set(Number::Feed, Origin::Typed),
            "plunge feed" => out.origins.set(Number::Plunge, Origin::Typed),
            _ => {}
        }
        record(&mut out.origins, &key(m.what), &m.typed, m.now, to, Some(speed));
    }
    out.feeds = moved;
    out
}

/// Keep what was typed beside the number `now`. The number that was typed, on
/// the tool and at the speed that it was typed for, needs no record.
fn record(origins: &mut NumberOrigins, what: &str, typed: &Stated, now: f64, to: &Cut<'_>, speed: Option<f64>) {
    let same_tool = typed.tool == to.name && origins::close(typed.diameter, to.tool.diameter) && typed.flutes == to.tool.flutes.unwrap_or(0);
    if same_tool && origins::close(typed.value, now) && speed.is_some_and(|s| origins::close(typed.rpm, s)) {
        origins.drop_record(what);
    } else {
        origins.remember(what, Stated { stands: now, ..typed.clone() });
    }
}

/// `value` of `op` as typed for `cut`.
fn typed_for(op: &Operation, cut: &Cut<'_>, value: f64) -> Option<Stated> {
    let rpm = cut.speed(op.spindle_rpm).filter(|_| posting::spins_spindle(cut.tool.kind))?;
    Some(Stated { value: usable(value)?, rpm, tool: cut.name.to_owned(), diameter: usable(cut.tool.diameter)?, flutes: cut.tool.flutes.unwrap_or(0), stands: value })
}

/// The origins of `op` with a record of what each typed number is made for.
pub(crate) fn remembered(op: &Operation, cut: &Cut<'_>) -> NumberOrigins {
    let mut out = op.origins.clone();
    if feeds(&op.params).is_empty() {
        return out;
    }
    let speed = op.spindle_rpm.map(|s| (SPEED.to_owned(), s));
    for (what, value) in speed.into_iter().chain(feeds(&op.params).into_iter().map(|(what, v)| (key(what), v))) {
        if op.origins.stated(&what, value).is_none()
            && let Some(typed) = typed_for(op, cut, value)
        {
            out.remember(&what, typed);
        }
    }
    out
}

/// The name of the typed speed, and of a typed feed, in the project file.
const SPEED: &str = "spindle_rpm";

fn key(what: &str) -> String {
    what.replace(' ', "_")
}

/// The chip table of a tool that the feeds were not typed for. Each typed feed
/// is judged by itself (the others at a crawl): one that is over the table gives
/// way to the own feed of the tool, never to a higher one. With the main feed the
/// others that belong to it give way too.
fn hold_to_the_table(op: &Operation, to: &Cut<'_>, speed: f64, out: &mut Changed, own_feeds: &[(&'static str, f64)]) {
    let main = main_feed(&op.params);
    let over = |m: &Moved| {
        let mut params = out.params.clone();
        each_feed(&mut params, |what, f| *f = if what == m.what { m.now } else { f.min(1.0) });
        let trial = Operation { tool: to.name.to_owned(), params, spindle_rpm: out.spindle_rpm, ..op.clone() };
        m.typed.tool != to.name && chip_pair::factor_in(to.material, &trial, to.tool, speed).is_some()
    };
    let main_over = out.feeds.iter().any(|m| m.what == main && over(m));
    let gives: Vec<bool> = out.feeds.iter().map(|m| m.typed.tool != to.name && (main_over || over(m))).collect();
    let its = |what: &str| own_feeds.iter().find(|(w, _)| *w == what);
    for (m, _) in out.feeds.iter_mut().zip(gives).filter(|(_, gives)| *gives) {
        // A feed that no tool states takes that of the main feed.
        let stated = if matches!(m.what, "feed" | "plunge feed") { its(m.what) } else { its(main) };
        if let Some((_, top)) = stated.filter(|(_, top)| m.now > *top) {
            (m.now, m.limit) = (*top, Some(Limit::Chip));
        }
    }
}
