//! What a new operation starts from (flow slice 12; slice 12e: the part's own
//! pockets, slots, circles and holes in `seed_model`). A new 2D Contour never
//! takes the outline of the stock, a cut that nobody asked for: it takes the
//! outline of the one part (O4, `seed_contour`), else it waits for a pick. A new Face cuts the stock away down to the model, not a skim at the stock
//! top that leaves the material on the part.
//!
//! The cut goes from the stock top to the model top (#7910, F5): in one pass
//! when the stepdown (the tool's cutting length, `seed_for_tool`) covers the
//! skin, else in equal steps no deeper than it; the first level is below the
//! stock top, never in the air. Without a model or without a stock there is
//! nothing to cut down to and the Face stays at the stock top. A model that
//! stands over its stock sets Cut Z at its top (main's #7910): that Face
//! cuts air and its path says so (`FACE_AIR_NOTE`).
//!
//! Provenance: our own defaults; that a face runs from the stock top to the
//! model top is public CAM practice, behaviour only.

use flecs_ecs::prelude::World;

use crate::machining2d::GenError;
use crate::schema::Operation;

use super::{Height, HeightReference, OpParams, OpType, SrcRef, resolve_height};

/// The source of an operation of `kind` on which nothing is picked: a new one,
/// or one whose last pick was taken out.
#[must_use]
/// Flow slice 12e (O1, O2): a kind that needs a place on the part (a pocket,
/// a slot, a circle) waits for one pick when the part offers none; it never
/// cuts the stock outline or fixed coordinates.
pub fn unpicked_source(kind: OpType) -> SrcRef {
    match kind {
        OpType::Contour | OpType::Pocket | OpType::Adaptive2D | OpType::Offset2D | OpType::Slot | OpType::Circular => {
            SrcRef::Selection(Vec::new())
        }
        _ => SrcRef::Stock,
    }
}

/// The refusal of an operation that waits for its picks, on the field that
/// takes them: one line that says what to pick.
pub(super) fn nothing_picked(op: &Operation) -> Option<GenError> {
    if !matches!(&op.src, SrcRef::Selection(items) if items.is_empty()) {
        return None;
    }
    let what = match op.params {
        OpParams::Contour { .. } => "no geometry is picked yet: pick the edges or the faces to cut, or choose a whole model as the source",
        OpParams::Pocket { .. } | OpParams::Adaptive2D { .. } | OpParams::Offset2D { .. } => {
            "no pocket is picked yet: pick the floor of the pocket, or the edges of the area to clear"
        }
        OpParams::Slot { .. } => "no slot is picked yet: pick the floor or the walls of the slot",
        OpParams::Circular { .. } => "no circle is picked yet: pick a round edge or a round floor",
        _ => return None,
    };
    Some(GenError::invalid_field(what, SOURCE_FIELD))
}

/// The row of the operation page that says what an operation cuts.
const SOURCE_FIELD: &str = "Source";

/// The most a new Face takes per pass where its tool states no cutting
/// length: the step that every other new 2D operation starts with.
const FACE_STEPDOWN: f64 = 5.0;

/// Seed the heights of a NEW Face in `setup` from its stock and its model.
/// No other kind changes, and a Face that has a Top keeps its heights. Its
/// stepdown is the most per pass; the equal-steps ladder lays the levels.
pub fn seed_for_part(world: &World, setup: Option<&str>, params: &mut OpParams) {
    marking_depth(params);
    super::seed_model::standing_top(world, setup, params);
    let start = Height::of(HeightReference::TopOfStock, 0.0);
    let finish = Height::of(HeightReference::TopOfModel, 0.0);
    let z = |h| resolve_height(world, setup, None, h);
    let (Some(stock), Some(model)) = (z(start), z(finish)) else { return };
    if let OpParams::Face { cut_z, top_z, stepdown, tilt: None, picks, .. } = params
        && model <= stock
        && top_z.is_none()
    {
        *cut_z = finish;
        *top_z = Some(start);
        *stepdown = Some(stepdown.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(FACE_STEPDOWN));
        picks.equal_steps = true;
        // #7910 walk: even rows (the entry over the stock is main's drop).
        picks.fitted = true;
    }
}

/// O11 (provisional): a new Engrave cuts 0.200 deep and a new Trace 0.300
/// below the top it runs on, not down to the bottom of the model: the
/// bottom is the top's own reference less the depth, so the page reads it
/// as a Depth.
fn marking_depth(params: &mut OpParams) {
    let (top, bottom, depth) = match params {
        OpParams::Engrave { top_z, bottom_z, .. } => (*top_z, bottom_z, ENGRAVE_DEPTH),
        OpParams::Trace { top_z, bottom_z, .. } => (*top_z, bottom_z, TRACE_DEPTH),
        _ => return,
    };
    *bottom = Height::of(top.reference, top.offset - depth);
}

/// The depth (mm) of a new Engrave (ops proposal 3.2).
pub const ENGRAVE_DEPTH: f64 = 0.2;
/// The depth (mm) of a new Trace (ops proposal 3.2).
pub const TRACE_DEPTH: f64 = 0.3;

#[cfg(test)]
#[path = "seed_part_tests.rs"]
mod tests;
