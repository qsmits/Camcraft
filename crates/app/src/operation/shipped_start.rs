//! A shipped tool that has no row for the material of the setup and that states its own
//! material (owner, 23 Dec): an operation starts with the suggestion of the chip table and
//! follows it, the speed, the feed and the plunge feed together, inside the limits of the machine. It
//! goes into the operation and never into the tool. The user's own tools keep their general
//! values, with the warning and the button.
//!
//! [`row_for`] is that suggestion as the row that the tool does not have, so the numbers of
//! an operation with a speed of its own are made in one place (`numbers::own`), also when
//! another speed is typed later. For a suggestion that the user took ("Use suggestion") it is
//! that of his own tool too. The one that runs by itself leaves out the raise for a thin chip of an adaptive cut:
//! the entry of such an operation cuts at its full width with the same feed.
//!
//! Provenance: our own rule over our own chip tables (`cutting`, `cutting_hole`).

use std::sync::OnceLock;

use flecs_ecs::prelude::World;

use super::OpParams;
use super::numbers::{Cut, own, usable};
use super::origins::{Number, Origin};
use crate::schema::Operation;
use crate::tools::{Tool, ToolKind};
use crate::{cutting, cutting_hole, cutting_rows, posting};
use camcraft_tools::cutting_rows::CuttingRow;

/// Is `tool` one of the shipped tools as it was shipped? Its own material and flutes, stated
/// where the catalog states none, and rows added for a material do not change what it is;
/// another cutter, other general values or another value in a shipped row make it the user's
/// own. A speed that was held to the spindle's `max` when the tool was added is no change,
/// and so are the flute and the free shank of a drill: an older build shipped other ones.
#[must_use]
pub(crate) fn is_shipped(tool: &Tool, max: Option<f64>) -> bool {
    static CATALOG: OnceLock<Vec<Tool>> = OnceLock::new();
    let drill = tool.kind == ToolKind::Drill;
    let general = |t: &Tool| cutting_rows::row_in(t, None).map_or((t.rpm, t.feed), |r| (r.rpm, r.feed));
    CATALOG.get_or_init(|| crate::tools::catalog().into_iter().map(|(_, t)| t).collect()).iter().filter(|c| c.kind == tool.kind && c.diameter == tool.diameter).any(|c| {
        let ((s, f), (s0, f0)) = (general(tool), general(c));
        let held = max.is_some_and(|m| s0 > m && (s - m.floor()).abs() < 1.0 && (f - f0 * s / s0).abs() <= 1.0);
        let stated = |own: bool, shipped: bool, same: bool| same || (own && !shipped);
        ((s, f) == (s0, f0) || held)
            && stated(tool.tool_material.is_some(), c.tool_material.is_some(), tool.tool_material == c.tool_material)
            && stated(tool.flutes.is_some(), c.flutes.is_some(), tool.flutes == c.flutes)
            && c.cutting.iter().filter(|r| !r.is_unknown()).all(|r| tool.cutting.contains(r))
            && (tool.corner_r, tool.tip_angle, tool.pitch, tool.width, tool.tip_diameter) == (c.corner_r, c.tip_angle, c.pitch, c.width, c.tip_diameter)
            && (drill || (tool.flute_len, tool.shank_len) == (c.flute_len, c.shank_len))
            && (tool.shank_d, tool.center_cutting) == (c.shank_d, c.center_cutting)
            && (&tool.outline, &tool.form, &tool.indexable) == (&c.outline, &c.form, &c.indexable)
    })
}

/// The suggestion for the material of `cut`, as the row that its shipped tool does not have;
/// inside the limits of the spindle. `None`: another source gives the numbers of `p`.
pub(super) fn row_for(p: &OpParams, cut: &Cut<'_>) -> Option<CuttingRow> {
    let (tool, material) = (cut.tool, cut.material?);
    let edge = tool.tool_material?;
    let hole = matches!(p, OpParams::Drill { .. });
    let drills = hole && cutting_hole::tabulated(tool.kind);
    let mills = cutting::tabulated(tool.kind) && cutting::feed_of(p).is_some();
    if !(drills || mills) || matches!(p, OpParams::Thread { .. }) || posting::feed_depends_on_spindle(p, Some(tool.kind)) {
        return None;
    }
    let has_values = || cutting_rows::row_in(tool, Some(material)).is_some_and(|r| r.material.is_some());
    if !cut.suggests && (has_values() || !is_shipped(tool, cut.hold.spindle)) {
        return None;
    }
    let spindle = crate::machine::Machine { spindle_max: cut.hold.spindle, spindle_min: cut.hold.least, ..Default::default() };
    let s = if drills { cutting_hole::compute(cut.name, tool, edge, material, Some(&spindle)) } else { cutting::compute(cut.name, tool, tool.flutes?, edge, material, if cut.suggests { cutting::adaptive_load(p) } else { None }, Some(&spindle)) }.ok()?;
    Some(CuttingRow::plain(Some(material), usable(s.rpm)?, usable(s.feed)?))
}

/// The speed of [`row_for`].
pub(super) fn speed(p: &OpParams, cut: &Cut<'_>) -> Option<f64> {
    row_for(p, cut).map(|row| row.rpm)
}

/// Did nobody type the feed that `op` runs? Its speed can come from the suggestion then: the
/// two are one pair.
pub(super) fn feed_is_its(op: &Operation) -> bool {
    op.origins.of(main_number(&op.params)) == Origin::Given
}

/// The feed that the program of `p` runs.
pub(super) fn main_number(p: &OpParams) -> Number {
    if matches!(p, OpParams::Drill { .. }) { Number::Plunge } else { Number::Feed }
}

/// The new operation `op`, whose tool gave its feeds, with the suggestion in their place.
pub(crate) fn made(world: &World, op: Operation) -> Operation {
    if op.spindle_rpm.is_some() || !feed_is_its(&op) {
        return op;
    }
    let Some(tool) = crate::tool_change::tool_named(world, &op.tool) else { return op };
    let cut = Cut::of_op(world, &op, &op.tool, &tool);
    let Some(rpm) = speed(&op.params, &cut) else { return op };
    let its = own(&op.params, Some(rpm), &cut);
    let mut op = Operation { spindle_rpm: Some(rpm), ..op };
    for n in [Number::Feed, Number::Plunge, Number::Return] {
        if op.origins.of(n) == Origin::Given {
            super::origins::put(&mut op.params, n, &its);
        }
    }
    op.origins.held_speed = true;
    op
}

/// Does `op` run the speed and the feed of the suggestion?
pub(super) fn runs(op: &Operation, cut: &Cut<'_>) -> bool {
    if !op.origins.held_speed || !feed_is_its(op) || op.spindle_rpm.is_none() || op.spindle_rpm != speed(&op.params, cut) {
        return false;
    }
    let main = super::cut_feeds::main_feed(&op.params);
    let of = |p: &OpParams| super::cut_feeds::feeds(p).into_iter().find(|(what, _)| *what == main).map(|(_, f)| f);
    of(&own(&op.params, op.spindle_rpm, cut)) == of(&op.params)
}
