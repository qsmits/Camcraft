//! The depth per pass a new Face takes from its tool (#7910; the owner's
//! decision of 23 Dec): at most half the diameter with an end mill (flat or
//! bull-nose), at most 2 mm with a face mill, never deeper than the cutting
//! length. A stepdown the tool states for the material wins, and a Face made
//! without a tool keeps the 0.5 mm of the kind.
//!
//! A face mill is a cutter with an indexable body (45 degrees, square
//! shoulder, high feed, round inserts) or one that does not cut to its
//! centre (a shell mill). It takes the smaller of the two numbers, as every
//! other cutter that is no plain end mill does.
//!
//! Provenance: our own defaults, from general machining practice.

use crate::cutting_rows::row_in;
use crate::operation::OpParams;
use crate::tools::{Tool, ToolKind, WorkMaterial};
use crate::units::{self, Unit};
use camcraft_tools::cutting_rows::steps_in_tool;

/// An end mill's depth per pass as a share of its diameter.
const END_MILL_SHARE: f64 = 0.5;
/// A face mill's most per pass, mm.
const FACE_MILL_DEPTH: f64 = 2.0;

fn usable(v: f64) -> Option<f64> {
    (v.is_finite() && v > 0.0).then_some(v)
}

/// Does `tool` face as a face mill, not as an end mill?
fn is_face_mill(tool: &Tool) -> bool {
    tool.indexable.is_some() || !tool.center_cutting
}

/// What bounds the step.
#[derive(Clone, Copy, PartialEq)]
enum Bound {
    Diameter,
    FaceMill,
    Length,
}

fn rule(tool: &Tool) -> Option<(f64, Bound)> {
    let half = END_MILL_SHARE * usable(tool.diameter)?;
    let end_mill = matches!(tool.kind, ToolKind::EndMill | ToolKind::BullNose) && !is_face_mill(tool);
    let mut step = (half, Bound::Diameter);
    if !end_mill && FACE_MILL_DEPTH < step.0 {
        step = (FACE_MILL_DEPTH, Bound::FaceMill);
    }
    if let Some(length) = usable(tool.flute_len).filter(|l| *l < step.0) {
        step = (length, Bound::Length);
    }
    Some(step)
}

/// The depth per pass of a new Face with `tool`, mm; `None` for a tool with
/// no usable diameter.
#[must_use]
pub fn face_step(tool: &Tool) -> Option<f64> {
    rule(tool).map(|(step, _)| step)
}

/// Where `step` comes from, for the page: the tool's values for the
/// material, or the rule. `None` for a number the user typed.
#[must_use]
pub fn face_step_source(tool: &Tool, material: Option<WorkMaterial>, step: f64, unit: Unit) -> Option<String> {
    let is = |v: f64| (v - step).abs() <= 1e-6;
    if let Some(stated) = steps_in_tool(tool, material).0 {
        let of = row_in(tool, material).and_then(|r| r.material).map_or("general", WorkMaterial::label);
        return is(stated).then(|| format!("from the tool's {of} values"));
    }
    let (_, bound) = rule(tool).filter(|(v, _)| is(*v))?;
    Some(match bound {
        Bound::Diameter => format!("= {END_MILL_SHARE} x D"),
        Bound::FaceMill => format!("= {} {} for a face mill", units::len(FACE_MILL_DEPTH, unit, 3), unit.suffix()),
        Bound::Length => "= the cutting length".to_owned(),
    })
}

/// Set the step of a new Face.
pub(super) fn seed(params: &mut OpParams, tool: &Tool) {
    if let (OpParams::Face { stepdown, .. }, Some(step)) = (params, face_step(tool)) {
        *stepdown = Some(step);
    }
}

/// A Face's step that still is what `old` gave under `prev` (its values for
/// the material, else the rule) becomes what `tool` gives under `material`;
/// a typed step stays. `true` when it moved.
pub(crate) fn follow(params: &mut OpParams, (old, prev): (&Tool, Option<WorkMaterial>), (tool, material): (&Tool, Option<WorkMaterial>)) -> bool {
    let of = |t: &Tool, m| steps_in_tool(t, m).0.or_else(|| face_step(t));
    let OpParams::Face { stepdown: Some(step), .. } = params else { return false };
    match (of(old, prev), of(tool, material)) {
        (Some(was), Some(now)) if (*step - was).abs() <= 1e-6 && (*step - now).abs() > 1e-9 => {
            *step = now;
            true
        }
        _ => false,
    }
}

/// A Face's stepover is a share of the cutter: with another diameter it keeps
/// that share, typed or not (owner, 23 Dec). A stepover in the new tool's row
/// still wins (`cutting_rows::retargeted_params`). `true` when it moved.
pub(super) fn stepover_follows(params: &mut OpParams, old: &Tool, tool: &Tool) -> bool {
    let OpParams::Face { stepover, .. } = params else { return false };
    match (usable(old.diameter), usable(tool.diameter)) {
        (Some(was), Some(now)) if was != now && stepover.is_finite() => {
            *stepover = ((*stepover * now / was * 1000.0).round() / 1000.0).max(0.001);
            true
        }
        _ => false,
    }
}
