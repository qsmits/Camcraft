//! What a new operation starts from (flow slice 12). A new 2D Contour has no
//! geometry until the user picks it: the outline of the stock is a cut that
//! nobody asked for. A new Face cuts the stock away down to the model, not a skim at the stock
//! top that leaves the material on the part.
//!
//! The cut goes from the stock top to the model top in steps of the stepdown,
//! so a thick skin of stock is never one bite. Without a model, without a
//! stock, or with a model that stands over its stock, there is nothing to
//! cut down to and the Face stays at the stock top.
//!
//! Provenance: our own defaults; that a face runs from the stock top to the
//! model top is public CAM practice, behaviour only.

use flecs_ecs::prelude::World;

use crate::machining2d::GenError;
use crate::schema::Operation;

use super::{Height, HeightReference, OpParams, OpType, SrcRef, resolve_height, stepdown_of};

/// The source of an operation of `kind` on which nothing is picked: a new one,
/// or one whose last pick was taken out.
#[must_use]
pub fn unpicked_source(kind: OpType) -> SrcRef {
    match kind {
        OpType::Contour => SrcRef::Selection(Vec::new()),
        _ => SrcRef::Stock,
    }
}

/// The refusal of an operation that waits for its picks, on the field that
/// takes them.
pub(super) fn nothing_picked(op: &Operation) -> Option<GenError> {
    let waits = matches!(op.params, OpParams::Contour { .. }) && matches!(&op.src, SrcRef::Selection(items) if items.is_empty());
    waits.then(|| GenError::invalid_field("no geometry is picked yet: pick the edges or the faces to cut, or choose a whole model as the source", SOURCE_FIELD))
}

/// The row of the operation page that says what an operation cuts.
const SOURCE_FIELD: &str = "Source";

/// The step of a new Face where it has none: the step that every other new
/// 2D operation starts with (`retype_params`).
const FACE_STEPDOWN: f64 = 5.0;

/// Seed the heights of a NEW Face in `setup` from its stock and its model.
/// No other kind changes, and a Face that has a Top or a stepdown keeps them.
pub fn seed_for_part(world: &World, setup: Option<&str>, params: &mut OpParams) {
    let start = Height::of(HeightReference::TopOfStock, 0.0);
    let finish = Height::of(HeightReference::TopOfModel, 0.0);
    let z = |h| resolve_height(world, setup, None, h);
    let (Some(stock), Some(model)) = (z(start), z(finish)) else { return };
    let step = stepdown_of(params).unwrap_or(FACE_STEPDOWN);
    if let OpParams::Face { cut_z, top_z, stepdown, tilt: None, .. } = params
        && model <= stock
        && top_z.is_none()
        && stepdown.is_none()
    {
        *cut_z = finish;
        *top_z = Some(start);
        *stepdown = Some(step);
    }
}

#[cfg(test)]
#[path = "seed_part_tests.rs"]
mod tests;
