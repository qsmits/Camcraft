//! Remaining work for a new hole operation and for a tool change.
//! Provenance: CamCraft's hole recognition, pick tolerances and owner walk.

use flecs_ecs::prelude::World;

use super::{
    BREP_HOLE_MATCH_MM, OpParams, SrcRef,
    origins::{Number, Origin},
};
use crate::drilling::{CycleChoice, DIAMETER_GROUP_TOL, Hole, THROUGH_CLEAR, spots};
use crate::machining2d::BoreStrategy;
use crate::schema::Operation;
use crate::tools::{Tool, ToolKind};
use crate::{model, setup};

pub const ALL_MADE: &str = "All holes have an operation. Pick holes in the view.";

pub fn list(params: &OpParams) -> Option<&[Hole]> {
    match params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, external: false, .. } => Some(holes),
        _ => None,
    }
}

fn replace(params: &mut OpParams, selected: Vec<Hole>) {
    match params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, external: false, .. } => *holes = selected,
        _ => {}
    }
}

pub(super) fn changed(before: &OpParams, after: &OpParams) -> bool {
    list(before) != list(after)
        || matches!((before, after),
        (OpParams::Drill { cross: a, .. }, OpParams::Drill { cross: b, .. }) if a != b)
}

pub fn automatic(op: &Operation) -> bool {
    op.origins.of(Number::Holes) == Origin::Given
        && list(&op.params).is_some()
        && !matches!(&op.params, OpParams::Drill { cross, .. } if !cross.is_empty())
}

pub fn matches_size(a: f64, b: f64) -> bool {
    (a - b).abs() <= DIAMETER_GROUP_TOL
}

fn same(a: &Hole, b: &Hole) -> bool {
    (a.xy.x - b.xy.x).hypot(a.xy.y - b.xy.y) <= BREP_HOLE_MATCH_MM
        && (a.entry_z - b.entry_z).abs() <= BREP_HOLE_MATCH_MM
        && matches_size(2.0 * a.radius, 2.0 * b.radius)
}

fn makes(params: &OpParams, tool: &Tool, h: &Hole) -> bool {
    let OpParams::Drill { cycle, .. } = params else { return true };
    if spots(*cycle, tool.kind) || matches!(tool.kind, ToolKind::SpotDrill | ToolKind::CenterDrill) {
        return false;
    }
    let d = 2.0 * h.radius;
    if tool.kind == ToolKind::Tap {
        return matches!(cycle, CycleChoice::Auto | CycleChoice::Tap | CycleChoice::FloatingTap | CycleChoice::ChipBreakTap)
            && super::seed_model::hole_fits(tool, d);
    }
    matches_size(tool.diameter, d)
}

fn assigned(world: &World, context: Option<&str>, src: &SrcRef, except: Option<&str>) -> Vec<Hole> {
    let here = setup::effective(world, context);
    let mut made = Vec::new();
    for (name, e) in setup::operation_order(world) {
        if except == Some(name.as_str()) {
            continue;
        }
        let Some(op) = model::operation_of(world, &e) else { continue };
        if op.suppressed || op.src != *src || setup::effective(world, op.setup.as_deref()) != here {
            continue;
        }
        let Some(holes) = list(&op.params) else { continue };
        let Some(tool) = model::find_by_name(world, &op.tool).and_then(|e| model::tool_of(world, &e)) else { continue };
        made.extend(holes.iter().copied().filter(|h| h.is_usable() && makes(&op.params, &tool, h)));
    }
    made
}

/// A read of the source in its own setup. Only recognized holes can be
/// marked, even if an old operation has a stale or manually entered list.
#[derive(Default)]
pub struct Remaining {
    pub covered: Vec<Hole>,
    free: Vec<Hole>,
}

impl Remaining {
    pub fn all_made(&self) -> bool {
        !self.covered.is_empty() && self.free.is_empty()
    }

    pub fn read(world: &World, context: Option<&str>, src: &SrcRef, except: Option<&str>, params: &OpParams) -> Self {
        if !matches!(src, SrcRef::Entity(_)) || list(params).is_none() {
            return Self::default();
        }
        let recognized = if matches!(params, OpParams::Bore { .. }) {
            super::material_holes::bore_mouths(world, context, src)
        } else {
            super::holes_of(world, context, src)
        };
        let Ok(holes) = recognized else { return Self::default() };
        let made = assigned(world, context, src, except);
        let (covered, free) =
            holes.into_iter().filter(|h| h.is_usable() && (2.0 * h.radius).is_finite()).partition(|h| made.iter().any(|m| same(h, m)));
        Self { covered, free }
    }

    // One size across blind and through holes. Keep the recognizer's order
    // inside the group and prefer the smaller diameter in a tie.
    fn largest(mut self, params: &OpParams, tool: Option<&Tool>, swap: bool) -> Vec<Hole> {
        if let Some(t) = tool {
            match params {
                OpParams::Drill { .. } if swap || t.kind == ToolKind::Tap => {
                    self.free.retain(|h| super::seed_model::hole_fits(t, 2.0 * h.radius));
                }
                OpParams::Thread { .. } => self.free.retain(|h| 2.0 * h.radius > t.diameter),
                OpParams::Bore { stock_to_leave, break_through, strategy, .. } => {
                    self.free.retain(|h| h.radius > t.diameter * 0.5 + stock_to_leave);
                    super::bore_reach::keep_borable(
                        &mut self.free,
                        t.diameter,
                        t.corner_r,
                        *stock_to_leave,
                        break_through.unwrap_or(THROUGH_CLEAR),
                        *strategy != BoreStrategy::Rings,
                    );
                }
                _ => {}
            }
        }
        let mut sizes: Vec<_> = self.free.iter().map(|h| 2.0 * h.radius).collect();
        sizes.sort_by(f64::total_cmp);
        let mut best = (0, 0.0);
        let mut rest = sizes.as_slice();
        while let Some(&d) = rest.first() {
            let count = 1 + rest[1..].partition_point(|&v| matches_size(v, d));
            if count > best.0 {
                best = (count, d);
            }
            rest = &rest[count..];
        }
        self.free.retain(|h| 2.0 * h.radius >= best.1 && matches_size(2.0 * h.radius, best.1));
        self.free
    }
}

pub(super) fn drill_for(world: &World, context: Option<&str>, src: &SrcRef, params: &OpParams, fitting: &[String]) -> Option<String> {
    let group = Remaining::read(world, context, src, None, params).largest(params, None, false);
    let d = 2.0 * group.first()?.radius;
    fitting
        .iter()
        .rev()
        .find(|name| {
            model::find_by_name(world, name)
                .and_then(|e| model::tool_of(world, &e))
                .is_some_and(|t| t.kind == ToolKind::Drill && matches_size(t.diameter, d))
        })
        .cloned()
}

/// What the creation command actually put in the new operation.
pub struct Summary {
    pub count: usize,
    pub diameter: Option<f64>,
    pub all_made: bool,
}

pub(crate) fn propose(world: &World, context: Option<&str>, src: &SrcRef, tool: Option<&Tool>, params: &mut OpParams) -> Summary {
    let remaining = Remaining::read(world, context, src, None, params);
    let done = remaining.all_made();
    let holes = remaining.largest(params, tool, false);
    let summary = Summary { count: holes.len(), diameter: holes.first().map(|h| 2.0 * h.radius), all_made: done };
    replace(params, holes);
    summary
}

/// A source edit is not New or Detect. Discard the old model's proposal
/// without selecting new coordinates until a tool change or explicit pick.
pub fn retarget(op: &mut Operation) {
    if automatic(op) {
        replace(&mut op.params, Vec::new());
    }
}

/// Same function for the page preview, link command and in-place resize.
/// Never transfer an explicit first or last hole to a different cut.
pub fn follow(world: &World, name: &str, op: &mut Operation, new: &Tool) {
    if !automatic(op) || !matches!(op.src, SrcRef::Entity(_)) {
        return;
    }
    if !op.params.path_picks().is_empty() {
        return;
    }
    let remaining = Remaining::read(world, op.setup.as_deref(), &op.src, Some(name), &op.params);
    let holes = remaining.largest(&op.params, Some(new), true);
    replace(&mut op.params, holes);
}
