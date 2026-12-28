//! The speed, the feeds and the steps of an operation for its tool, material
//! and machine as they are now. The one place that calculates them; every door
//! (a new operation, another tool, another material, another setup, a paste, a
//! typed speed, an edit of the tool or the machine) asks it.
//!
//! - [`own`]: the numbers that nobody typed. The feed of the tool for the
//!   material, a quarter of it down; under a typed speed the feed per tooth of
//!   the tool at that speed. Never a stored number, and never compared with one.
//! - [`follow`] (`landing`): an existing operation after a change outside of its open page.
//!   A typed speed keeps its surface speed, a typed feed its feed per tooth, and neither goes
//!   above what was typed. What nobody typed is [`own`] again, up and down.
//! - Another machine is such a change too, for what nobody typed. Generate takes the numbers that stand.
//! - A feed that is made from another one is rounded down (`whole_down`). The ones that are
//!   made from the cutting feed are at most their share of the one that runs, also where the
//!   user typed that one (`cut_feeds::hold_to_share`).
//! - Each feed is held to the machine: across to X and Y, down to Z. One that nobody
//!   typed is held to the maximum chip load of the tool too (`chip_limit`).
//! - A Drill and a Thread never get more than their tool states: the post
//!   refuses more (`feed_rating`).
//!
//! Provenance: our own law; Vc = pi D n and F = fz z n of any machining handbook.

use flecs_ecs::prelude::World;

use super::{OpParams, chip_limit};
use super::cut_feeds::hold_to_share;
use super::feed_hold::FeedHold;
pub(crate) use super::landing::{Changed, Limit, Moved, MovedSpeed, Stood, at, follow, land_copy, proven, remembered, speed_on};
use super::origins::{self, Number, Origin, Value};
use crate::machining2d::Lead;
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::commands::tool::clamp::whole_down;
use crate::{cutting, cutting_rows};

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
    /// The operation runs a suggestion that the user took: the source of its numbers in
    /// place of a tool that has no values for the material, also of his own.
    pub suggests: bool,
}

/// The kind of the machine of a setup; `None`: a part in the spindle, which takes each kind.
pub(crate) fn machine_kind(world: &World, setup: Option<&str>) -> Option<crate::machine::Kind> {
    (!crate::part_in_spindle::active(world, setup)).then(|| crate::machine::kind_of_setup(world, setup))
}

/// The name of the operation's own speed in the project file.
pub(crate) const SPEED: &str = "speed";

/// The name of a feed in the project file, from its row.
pub(crate) fn key(what: &str) -> String {
    what.replace(' ', "_")
}

/// Did nobody type the feed `what` of `op`?
pub(crate) fn is_given(op: &Operation, what: &str) -> bool {
    match what {
        "feed" => op.origins.of(Number::Feed) == Origin::Given,
        "plunge feed" => op.origins.of(Number::Plunge) == Origin::Given,
        _ => false,
    }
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
        Self { name, tool, material: crate::stock_material::in_force(world, setup), document: cutting::material_of(world), hold: FeedHold::of(world, setup), suggests: false }
    }

    /// `tool`, named `name`, for `op`. The limits of a machine that does not run the operation (a
    /// lathe under a pocket) say nothing of it.
    pub(crate) fn of_op(world: &World, op: &Operation, name: &'a str, tool: &'a Tool) -> Self {
        let setup = op.setup.as_deref();
        let runs = machine_kind(world, setup).is_none_or(|kind| op.params.kind().info().admits(kind));
        let cut = Self::of(world, setup, name, tool);
        if runs { cut } else { Self { hold: FeedHold::default(), ..cut } }.taken(op)
    }

    /// Does `op`, on this tool, run a suggestion that the user took? A shipped tool starts with
    /// one of its own (`shipped_start`).
    pub(crate) fn taken(self, op: &Operation) -> Self {
        Self { suggests: op.origins.held_speed && op.tool == self.name && !super::shipped_start::runs(op, &self), ..self }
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
    let start = p.clone();
    take(p, cut);
    chip_limit::hold(p, cut.tool, cut.speed(None), &start);
    cut.hold.axes(p);
    hold_to_share(p, |_| true);
}

/// `params` with every number that the tool gives: what stands there when
/// nobody typed any. `speed`: the one that the operation states. A Face in one
/// level and a lead that is no arc stay so.
#[must_use]
pub(crate) fn own(params: &OpParams, speed: Option<f64>, cut: &Cut<'_>) -> OpParams {
    let mut q = params.clone();
    let start = super::seed_params(params.kind().ordinal());
    // At a speed of its own a shipped tool without a row for the material gives the feed per
    // tooth of the suggestion, not that of its general values.
    let suggested = speed.and_then(usable).and_then(|_| super::shipped_start::row_for(params, cut)).map(|row| {
        let mut tool = cut.tool.clone();
        tool.cutting.retain(|r| r.material != row.material);
        tool.cutting.push(row);
        tool
    });
    let source = Cut { tool: suggested.as_ref().unwrap_or(cut.tool), ..*cut };
    // From the start values of the kind: a feed or a step that the row of
    // another tool or material gave is taken back.
    for n in [Number::Feed, Number::Plunge, Number::Return, Number::Stepover, Number::Stepdown] {
        origins::put(&mut q, n, &start);
    }
    let at = speed.and_then(usable).zip(source.tool_speed()).map(|(s, its)| s / its);
    // The feed of the typed speed is held below, not that of the tool's speed.
    take(&mut q, &Cut { hold: if at.is_some() { FeedHold::default() } else { cut.hold }, ..source });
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
    chip_limit::hold(&mut q, cut.tool, cut.speed(speed), &start);
    cut.hold.axes(&mut q);
    hold_to_share(&mut q, |_| true);
    if matches!(params, OpParams::Face { stepdown: None, .. }) {
        origins::put(&mut q, Number::Stepdown, params);
    }
    if !matches!(origins::read(params).of(Number::Lead), Some(Value::Shape(Lead::Arc { .. }))) {
        origins::put(&mut q, Number::Lead, params);
    }
    q
}

/// The speed of the suggestion, where it is the source of the numbers of `op` on `cut`.
/// `ran`: the operation ran one already, so a feed that was typed beside it leaves it.
pub(crate) fn suggested_speed(op: &Operation, cut: &Cut<'_>, ran: bool) -> Option<f64> {
    super::shipped_start::speed(&op.params, cut).filter(|_| ran || super::shipped_start::feed_is_its(op))
}

/// `f`, and for a Drill and a Thread at most what the tool states.
fn rated(f: f64, p: &OpParams, cut: &Cut<'_>) -> f64 {
    cut.rating(p).map_or(f, |top| f.min(top))
}

/// After an edit from `before` to `next` that the user made. `stated`: the numbers that he
/// gave, by their names in the file, also where the value is the one of before; what the
/// edit changed was given too. Those stand as they are, and what nobody typed goes with them.
#[must_use]
pub(crate) fn after_edit(world: &World, before: &Operation, mut next: Operation, stated: &[String]) -> Operation {
    for what in stated {
        next.origins.state(what);
    }
    if before.spindle_rpm == next.spindle_rpm && before.params == next.params {
        return next;
    }
    let Some(tool) = crate::model::find_by_name(world, &next.tool).and_then(|e| crate::model::tool_of(world, &e)) else { return next };
    let cut = Cut { suggests: Cut::of_op(world, before, &before.tool, &tool).suggests, ..Cut::of_op(world, &next, &next.tool, &tool) };
    let mut given = stated.to_vec();
    if before.spindle_rpm != next.spindle_rpm {
        next.origins.state(SPEED);
        given.push(SPEED.to_owned());
    }
    let out = follow(before, &next, &cut, &cut, false, &given);
    if out.params != next.params {
        next.stamp = None;
    }
    Operation { params: out.params, spindle_rpm: out.spindle_rpm, origins: out.origins, ..next }
}

/// What the numbers of an operation are made for, for "did it change?".
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Inputs {
    material: (Option<WorkMaterial>, Option<WorkMaterial>),
    /// The tool with everything that gives no number left out.
    tool: Tool,
    hold: FeedHold,
}

impl Inputs {
    pub(crate) fn but_the_machine(mut self) -> Self {
        self.hold = FeedHold::default();
        self
    }

    pub(crate) fn of(cut: &Cut<'_>) -> Self {
        let plain = Tool { material_group: String::new(), shank_d: 0.0, shank_len: 0.0, holder_d: 0.0, holder_len: 0.0, ..cut.tool.clone() };
        Self {
            material: (cut.material, cut.document),
            tool: plain,
            hold: cut.hold,
        }
    }
}
