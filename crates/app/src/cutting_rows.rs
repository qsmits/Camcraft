//! The per-material cutting-data seam (#890): which row of a tool's
//! table the workpiece material picks, and the seeds that carry it into
//! the numbers the program runs - the tool's running `rpm` / `feed` (the
//! post reads `Tool::rpm`) and an operation's milling feed, stepdown and
//! stepover.
//!
//! #2015: the row in force is the one naming the material, else the
//! tool's `Unknown` row. For an operation the material is its setup
//! stock's, else the document's ([`crate::stock_material::in_force`]).
//! #8143: the spindle speed an operation runs is read from that row too,
//! per operation ([`rpm_in`]) - at the post, at generation (a tap's feed is
//! pitch x that speed) and in the stamp; the tool's own `rpm` is the
//! `Unknown` row's value. A row's missing stepdown or stepover falls back
//! to the `Unknown` row's.
//!
//! Provenance: our own seam over `camcraft_tools::cutting_rows`.
//!
//! Safety law: nothing here runs on load. A row moves posted numbers
//! only inside a command the user (or an agent) issued - `AddTool`,
//! `ChangeTool` when the table itself is edited, `SetWorkMaterial`,
//! `SetStockMaterial`, `EditOperationLinks` retargeting a tool, and the
//! quick-add of a new operation - each one undo step. A number that the
//! user typed stays, and one that nobody typed follows the row in force
//! (`operation::numbers`), S and F from one row. #2598: a Drill or Thread op takes its
//! tool's stated feed at the quick-add and at a retarget, and a feed
//! above it is refused at the post (`operation::feed_rating`).

use flecs_ecs::prelude::World;

use crate::cutting;
use crate::operation::OpParams;
use crate::tools::{Tool, WorkMaterial};
use camcraft_tools::cutting_rows::{self as rows, CuttingRow};

/// The row of `tool`'s table in force for `material`: the row naming
/// it, else the `Unknown` row.
#[must_use]
pub fn row_in(tool: &Tool, material: Option<WorkMaterial>) -> Option<CuttingRow> {
    rows::row_in_tool(tool, material)
}

/// The row in force for the material in force on the active setup
/// (#8143: the stock's, else the document's), where a new operation lands.
#[must_use]
pub fn row_of(world: &World, tool: &Tool) -> Option<CuttingRow> {
    row_in(tool, crate::stock_material::in_force(world, crate::setup::active(world).as_deref()))
}

/// #8143: the spindle speed an operation of `setup` runs `tool` at, from
/// the tool's row for the material in force on that setup (the row naming
/// it, else the `Unknown` row = the tool's own rpm). A row that states no
/// usable speed leaves the tool's own. An operation's own spindle speed
/// (`Operation::spindle_rpm`) is applied by the caller and wins over this.
#[must_use]
pub fn rpm_in(world: &World, setup: Option<&str>, tool: &Tool) -> f64 {
    rpm_for(tool, crate::stock_material::in_force(world, setup))
}

/// The speed that `tool` runs `material` at: [`rpm_in`] for a stated material.
#[must_use]
pub(crate) fn rpm_for(tool: &Tool, material: Option<WorkMaterial>) -> f64 {
    row_in(tool, material)
        .map(|r| r.rpm)
        .filter(|r| r.is_finite() && *r > 0.0)
        .unwrap_or(tool.rpm)
}

/// The row that NAMES `material` (no `Unknown` fallback).
fn named_row(tool: &Tool, material: Option<WorkMaterial>) -> Option<CuttingRow> {
    row_in(tool, material).filter(|r| r.material.is_some())
}

/// `tool` with its running rpm / feed taken from the row in force for
/// `material`, or `None` when the tool has no such row or the numbers
/// already match (no no-op edits). Moving them away from a derived
/// `Unknown` row stores that row first, so the default is kept.
#[must_use]
pub fn seeded_for(tool: &Tool, material: Option<WorkMaterial>) -> Option<Tool> {
    let r = row_in(tool, material)?;
    if tool.rpm == r.rpm && tool.feed == r.feed {
        return None;
    }
    let mut next = tool.clone();
    rows::ensure_unknown_row(&mut next);
    next.rpm = r.rpm;
    next.feed = r.feed;
    rows::canonical(&mut next);
    Some(next)
}

/// #2015: an edit that moves the running rpm / feed but leaves the
/// table alone, while the `Unknown` row is the row in force, moves that
/// row with them - so the `Unknown` row stays what the tool runs when
/// no row names the material, and a later material change never puts
/// back numbers the user had replaced.
pub fn follow_running(prev: &Tool, next: &mut Tool, material: Option<WorkMaterial>) {
    // An editor shows the derived row and hands it back untouched: it
    // stays derived, so it follows the new numbers by itself.
    if rows::unknown_row(&prev.cutting).is_none()
        && let Some(i) = next.cutting.iter().position(|r| rows::is_derived_unknown(r, prev.rpm, prev.feed))
    {
        next.cutting.remove(i);
    }
    if next.cutting != prev.cutting || (next.rpm == prev.rpm && next.feed == prev.feed) {
        return;
    }
    if named_row(next, material).is_some() {
        return;
    }
    let (rpm, feed) = (next.rpm, next.feed);
    if let Some(r) = next.cutting.iter_mut().find(|r| r.is_unknown()) {
        r.rpm = rpm;
        r.feed = feed;
    }
}

/// #8143: `tool` with the row in force for `material` stating speed `rpm`
/// (and `feed` when given): the row naming the material, else the `Unknown`
/// row (stored on the way, and the tool's own speed with it) - the row
/// [`rpm_in`] reads, so what is written is what posts.
#[must_use]
pub fn with_row_speed(tool: &Tool, material: Option<WorkMaterial>, rpm: f64, feed: Option<f64>) -> Tool {
    let mut next = tool.clone();
    let named = material.and_then(|m| next.cutting.iter_mut().find(|r| r.material == Some(m) && !r.is_recipe()));
    if let Some(r) = named {
        r.rpm = rpm;
        r.feed = feed.unwrap_or(r.feed);
        return next;
    }
    // A stored Unknown row is the row in force: write it alone (the tool's own numbers
    // stay the document's seed). Otherwise the tool's own numbers are the Unknown row.
    if let Some(u) = next.cutting.iter_mut().find(|r| r.is_unknown()) {
        u.rpm = rpm;
        u.feed = feed.unwrap_or(u.feed);
    } else {
        next.rpm = rpm;
        next.feed = feed.unwrap_or(next.feed);
    }
    rows::canonical(&mut next); // a stored Unknown row that only repeats the numbers is derived again
    next
}

/// `next`, where the user gave a speed and no feed: a tool states a feed per tooth, so the
/// feed that stands beside a new speed goes with it, not rounded yet
/// (`ChangeTool::speed_alone` holds it to the machine first). `rows`: also in the rows of the
/// table. Refused where the feed that is made so is under 1 mm/min.
pub(crate) fn speed_alone(prev: &Tool, mut next: Tool, rows: bool) -> Result<Tool, String> {
    if crate::operation::chip_limit::of_a_lathe(next.kind) {
        return Ok(next);
    }
    // A tap feeds at its pitch.
    let taps = next.kind == crate::tools::ToolKind::Tap;
    let follow = |was: (f64, f64), now: (f64, f64)| {
        let usable = [was.0, was.1, now.0].iter().all(|v| v.is_finite() && *v > 0.0);
        if !usable || was.0 == now.0 || was.1 != now.1 {
            return Ok(now.1);
        }
        let feed = was.1 * now.0 / was.0;
        if feed < 1.0 && was.1 >= 1.0 && !taps {
            return Err(format!("the feed of {} mm/min at {:.0} rpm is {feed:.2} mm/min at {:.0} rpm, and a program states no feed under 1 mm/min: state a feed too", was.1, was.0, now.0));
        }
        Ok(feed)
    };
    next.feed = follow((prev.rpm, prev.feed), (next.rpm, next.feed))?;
    for row in next.cutting.iter_mut().filter(|r| rows && !r.is_recipe()) {
        if let Some(was) = prev.cutting.iter().find(|r| r.material == row.material && !r.is_recipe()) {
            row.feed = follow((was.rpm, was.feed), (row.rpm, row.feed))?;
        }
    }
    Ok(next)
}

/// #8143: where the speed of `tool` for `material` comes from, in words.
#[must_use]
pub fn speed_source(tool: &Tool, material: Option<WorkMaterial>) -> String {
    match named_row(tool, material).and_then(|r| r.material) {
        Some(m) => format!("the {} row", m.label()),
        None if tool.cutting.is_empty() => "the tool's own speed".to_owned(),
        None => "the tool's Unknown row".to_owned(),
    }
}

/// The stepdown and stepover fields an operation kind states in mm, as
/// the cutting-data rows seed them: the pocket family, the slot, the
/// 3-D and multi-axis roughing ladders, the staged face (its stepdown
/// only when staged) and the 2-D contour's stepdown.
pub fn steps_mut(p: &mut OpParams) -> (Option<&mut f64>, Option<&mut f64>) {
    match p {
        OpParams::Pocket { stepdown, stepover, .. }
        | OpParams::Adaptive2D { stepdown, stepover, .. }
        | OpParams::Offset2D { stepdown, stepover, .. }
        | OpParams::Slot { stepdown, stepover, .. }
        | OpParams::Pocket3D { stepdown, stepover, .. }
        | OpParams::MultiAxisRough { stepdown, stepover, .. } => (Some(stepdown), Some(stepover)),
        OpParams::Face { stepdown, stepover, .. } => (stepdown.as_mut(), Some(stepover)),
        OpParams::RotaryOffset { stepdown, stepover, .. } => (Some(stepdown), Some(stepover)),
        OpParams::Contour { stepdown, .. }
        | OpParams::Trace { stepdown, .. }
        | OpParams::Engrave { stepdown, .. }
        | OpParams::VCarve { stepdown, .. }
        | OpParams::Bore { stepdown, .. } => (Some(stepdown), None),
        _ => (None, None),
    }
}

/// The stepdown the verifier's plunge depth law reads (#3679): the kinds
/// that cut in vertical levels and state a stepdown in mm, as
/// [`steps_mut`] seeds them. `None` - every kind that cuts no levels
/// (drills, bores, threads, the turning, wire and plasma families) -
/// keeps the law silent.
#[must_use]
pub fn plunge_stepdown(p: &OpParams) -> Option<f64> {
    match p {
        OpParams::Contour { stepdown, .. }
        | OpParams::Pocket { stepdown, .. }
        | OpParams::Offset2D { stepdown, .. }
        | OpParams::Slot { stepdown, .. }
        | OpParams::TrochoidalSlot { stepdown, .. }
        | OpParams::Adaptive2D { stepdown, .. }
        | OpParams::Pocket3D { stepdown, .. }
        | OpParams::MultiAxisRough { stepdown, .. } => Some(*stepdown),
        // Staged facing only: `None` faces in one level at `cut_z`.
        OpParams::Face { stepdown, .. } => *stepdown,
        _ => None,
    }
}

/// Seed `params` from `tool`'s rows for `material`: the feed from the row in
/// force, the one that [`rpm_in`] reads, so S and F are one pair (a Face its
/// plunge feed too, a share of it), the stepdown / stepover from that row
/// (each missing one from the `Unknown` row). `true` when anything moved.
pub(crate) fn seed_into(params: &mut OpParams, tool: &Tool, material: Option<WorkMaterial>) -> bool {
    let mut moved = false;
    if let (Some(to), Some(feed)) = (crate::operation::tool_seed::proposed_feed(tool, material), cutting::feed_mut(params))
        && *feed != to
    {
        *feed = to;
        moved = true;
        if let OpParams::Face { plunge_feed, .. } = params {
            *plunge_feed = crate::operation::tool_seed::plunge_of(to);
        }
    }
    let (down, over) = rows::steps_in_tool(tool, material);
    let (down_f, over_f) = steps_mut(params);
    for (want, field) in [(down, down_f), (over, over_f)] {
        if let (Some(v), Some(f)) = (want, field)
            && *f != v
        {
            *f = v;
            moved = true;
        }
    }
    moved
}

/// A milling feed, stepdown and stepover from the tool's rows for the
/// material in force on the active setup; a Drill or Thread op takes the
/// tool's stated feed (#2598, [`crate::operation::feed_rating::seed_into`]).
/// The rows alone: a new operation takes `operation::seed_for_tool`, which
/// holds the feeds to the machine too.
pub fn seed_feed_for_tool(world: &World, params: &mut OpParams, tool: &Tool) {
    let material = crate::stock_material::in_force(world, crate::setup::active(world).as_deref());
    seed_into(params, tool, material);
    crate::operation::feed_rating::seed_into(params, tool, material, cutting::material_of(world));
}
