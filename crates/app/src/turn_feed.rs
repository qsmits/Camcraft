//! #9631: the feed of a turning operation for one turn of the work, as its
//! insert states it.
//!
//! An operation stores its feeds in mm/min, and a lathe post writes
//! F = feed / S with S the speed that the section commands
//! (`posting::posted_rpm_in`), also under constant surface speed, where the
//! spindle turns at another speed. So a feed that is made as (feed per turn) x
//! (that S) posts as the stated feed per turn, whatever the spindle does and
//! whatever maximum the machine, the chuck or the tool has.
//!
//! This module only lowers a feed. The fixed start values of the kind are the
//! most that it gives, so no program feeds faster than before it.
//!
//! - A new operation starts at the feed that its insert states, and plunges at
//!   half of it, the share of "Suggested" (`cutting_turn::compute`). Each of the
//!   two is at most the start value of the kind.
//! - Another insert, or another material, can lower a feed that is still a start
//!   value. It raises none: the document does not say who typed a number.
//! - A stated feed that a program would write as zero counts as not stated
//!   ([`LEAST_PER_TURN`]).
//! - An operation that feeds above what its insert states gets a note
//!   ([`finding`]). The note never holds the post.
//!
//! A blade, a form gauge and a threading insert go into the work at the plunge
//! feed. The program has no other feed of theirs: a thread runs at its lead.
//!
//! Provenance: feed per minute = feed per turn x turns per minute, the turning
//! relation of any machining handbook; the rest is our own rule.

use flecs_ecs::prelude::World;

use crate::chip_pair::{BLOCK_FACTOR, Finding};
use crate::cutting_rows::row_in;
use crate::operation::{OpParams, seed_params};
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::units::{self, MM_PER_INCH, Unit};

/// The plunge feed as a share of the cutting feed.
const PLUNGE_SHARE: f64 = 0.5;
/// The least feed for one turn (mm) that each lathe post writes as a number above
/// zero, in mm and in inch. The coarsest F has four decimals of an inch, so half of
/// its last digit is the limit; half of the last digit of a feed in the stream (0.001
/// mm/min) comes on top, for a spindle that turns one time in a minute.
pub const LEAST_PER_TURN: f64 = 0.5 * (1e-4 * MM_PER_INCH + 1e-3);
/// Two feeds (mm/min) that are the same number.
const SAME: f64 = 1e-6;

/// The cutting and the plunge feed, mm/min.
type Feeds = (f64, f64);

/// The feed for one turn (mm) that `tool` states for `material`: its turning
/// data. Else its feed and its speed, from the row in force. A row that names
/// the material can lower the turning data, and never raise it. `None` when the
/// tool states no usable pair: one whose plunge feed is a number in each program.
#[must_use]
pub fn stated(tool: &Tool, material: Option<WorkMaterial>) -> Option<f64> {
    let written = |per_turn: &f64| per_turn.is_finite() && PLUNGE_SHARE * per_turn >= LEAST_PER_TURN;
    let per = |feed: f64, rpm: f64| Some(feed / rpm).filter(|f| rpm > 0.0 && written(f));
    let row = row_in(tool, material);
    let pair = row.as_ref().and_then(|r| per(r.feed, r.rpm)).or_else(|| per(tool.feed, tool.rpm));
    match tool.turning.filter(camcraft_tools::turning_data::TurningData::is_sane).map(|t| t.feed_per_rev).filter(written) {
        Some(own) if row.is_some_and(|r| r.material.is_some()) => Some(pair.map_or(own, |p| p.min(own))),
        Some(own) => Some(own),
        None => pair,
    }
}

/// The tool, the material and the own speed that an operation runs with.
#[derive(Clone, Copy)]
struct Run<'a> {
    tool: &'a Tool,
    material: Option<WorkMaterial>,
    own: Option<f64>,
}

impl Run<'_> {
    /// The speed that the program commands, which its F divides by.
    fn rpm(&self) -> f64 {
        self.own.unwrap_or_else(|| crate::cutting_rows::rpm_for(self.tool, self.material))
    }

    /// The feeds of a new operation: those of the insert, each at most the start
    /// value `kind`; `kind` itself where the insert states none.
    fn start(&self, kind: Feeds) -> Feeds {
        let its = stated(self.tool, self.material).map(|f| f * self.rpm()).filter(|f| f.is_finite() && *f > 0.0);
        its.map_or(kind, |f| (kind.0.min(f), kind.1.min(PLUNGE_SHARE * f)))
    }
}

/// The cutting and the plunge feed of a turning kind, Threading too.
fn feeds_mut(params: &mut OpParams) -> Option<(&mut f64, &mut f64)> {
    match params {
        OpParams::Threading { feed, plunge_feed, .. } => Some((feed, plunge_feed)),
        other => crate::cutting_turn::turn_feeds_mut(other),
    }
}

/// Does the program of `params` have the plunge feed alone?
fn plunges_only(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::GrooveRough { .. } | OpParams::GrooveFinish { .. } | OpParams::Part { .. } | OpParams::FormTurning { .. } | OpParams::Threading { .. }
    )
}

/// The feeds of `params`, for a kind that feeds per turn.
fn feeds_of(params: &OpParams) -> Option<Feeds> {
    feeds_mut(&mut params.clone()).map(|(f, p)| (*f, *p))
}

/// The fixed start values of the kind of `params`.
fn kind_start(params: &OpParams) -> Option<Feeds> {
    feeds_of(&seed_params(params.kind().ordinal()))
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < SAME
}

/// `params` after the change from `was` to `now`. A feed that is still a start value,
/// of the kind or of `was`, goes down to that of `now`. Nothing goes up, and a typed
/// number stays. `None` when nothing moves.
fn follow(params: &OpParams, was: Option<Run<'_>>, now: Run<'_>) -> Option<OpParams> {
    let kind = kind_start(params)?;
    let (was, to) = (was.map_or(kind, |w| w.start(kind)), now.start(kind));
    let mut next = params.clone();
    let (feed, plunge) = feeds_mut(&mut next)?;
    let mut moved = false;
    for (field, starts, to) in [(feed, [kind.0, was.0], to.0), (plunge, [kind.1, was.1], to.1)] {
        let is_start = starts.iter().any(|s| same(*s, *field));
        if is_start && to < *field && !same(*field, to) {
            *field = to;
            moved = true;
        }
    }
    moved.then_some(next)
}

/// The feeds of a NEW operation, whose `params` have the start values of its kind,
/// from its insert `tool` for `material`, at the speed `own` when it has one.
pub(crate) fn seed_into(params: &mut OpParams, tool: &Tool, material: Option<WorkMaterial>, own: Option<f64>) {
    if let (Some(kind), Some((feed, plunge))) = (kind_start(params), feeds_mut(params)) {
        (*feed, *plunge) = Run { tool, material, own }.start(kind);
    }
}

/// The start values `params` of a new operation on the active setup, at the
/// speed `own` that it is made with.
#[must_use]
pub(crate) fn at_own_speed(world: &World, mut params: OpParams, tool: &str, own: f64) -> OpParams {
    if let Some(tool) = tool_named(world, tool) {
        seed_into(&mut params, &tool, crate::stock_material::in_force(world, crate::setup::active(world).as_deref()), Some(own));
    }
    params
}

/// `params` of an operation with its own speed `own`, when it goes from the tool and the material
/// `was` to `now`. `None` when nothing moves.
#[must_use]
pub(crate) fn on_change(params: &OpParams, own: Option<f64>, was: (&Tool, Option<WorkMaterial>), now: (&Tool, Option<WorkMaterial>)) -> Option<OpParams> {
    let run = |(tool, material)| Run { tool, material, own };
    follow(params, Some(run(was)), run(now))
}

/// The feeds of the turning operation `params` go down with the speed, from `was` to `now` rpm, in
/// whole mm/min. None goes up.
pub(crate) fn hold_per_turn(params: &mut OpParams, was: Option<f64>, now: Option<f64>) {
    let Some(share) = was.zip(now).map(|(was, now)| now / was).filter(|share| *share > 0.0 && *share < 1.0) else { return };
    if let Some((feed, plunge)) = crate::cutting_turn::turn_feeds_mut(params) {
        for f in [feed, plunge] {
            *f = (*f * share + 1e-6).floor().max(f.min(1.0));
        }
    }
}

fn tool_named(world: &World, name: &str) -> Option<Tool> {
    crate::model::find_by_name(world, name).and_then(|e| crate::model::tool_of(world, &e))
}

/// Does `op` post its thread as a cycle?
fn is_cycle(world: &World, op: &Operation) -> bool {
    matches!(op.params, OpParams::Threading { .. })
        && crate::setup_post_options::of(world, op.setup.as_deref()).threading == crate::schema::ThreadingOutput::G76Cycle
}

/// A feed per turn in the document's unit.
fn per_turn(mm: f64, unit: Unit) -> String {
    match unit {
        Unit::Millimeters => format!("{mm:.4} mm"),
        Unit::Inches => format!("{:.5} in", mm / MM_PER_INCH),
    }
}

/// The note on the operation `op`, named `name`, that posts the speed `rpm`:
/// it feeds above what its insert states, or its insert states no feed and it
/// still has the start value. A note only: its factor never blocks a post.
#[must_use]
pub(crate) fn finding(world: &World, name: &str, op: &Operation, tool: &Tool, rpm: f64) -> Option<Finding> {
    let (feed, plunge) = feeds_of(&op.params)?;
    // The cycle of a thread (G76) has no plunge feed in its program.
    if !(rpm.is_finite() && rpm > 0.0) || is_cycle(world, op) {
        return None;
    }
    let unit = units::of(world);
    let Some(most) = stated(tool, crate::stock_material::in_force(world, op.setup.as_deref())) else {
        return kind_start(&op.params).is_some_and(|s| same(s.0, feed) || same(s.1, plunge)).then(|| Finding {
            factor: 1.0,
            message: format!("{name}: tool {} states no feed per turn that a program can hold, so the feed of this operation is a start value - state the feed of the insert", op.tool),
            phrase: format!("the feed is a start value: {} states no feed per turn", op.tool),
        });
    };
    let (what, feed) = if plunge > feed || plunges_only(&op.params) { ("plunge feed", plunge) } else { ("feed", feed) };
    let runs = feed / rpm;
    let (runs_at, states) = (per_turn(runs, unit), per_turn(most, unit));
    // Two feeds that read the same are the same in the program.
    (runs > most && runs_at != states).then(|| {
        Finding {
            factor: (runs / most).min(BLOCK_FACTOR),
            message: format!("{name}: the {what} is {runs_at} per turn at {rpm:.0} rpm, above the {states} that tool {} states - lower the {what}, or state the higher feed on the tool", op.tool),
            phrase: format!("{what} {runs_at} per turn, above the {states} that {} states", op.tool),
        }
    })
}
