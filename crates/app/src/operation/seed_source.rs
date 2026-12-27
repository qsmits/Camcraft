//! The source of a NEW operation when its creator names none (#8332):
//! a turning kind takes the one part of the document, every other kind
//! the stock. A lathe operation judged against the raw bar reads its
//! last pass on the part's face as a finish-envelope gouge (one nose
//! radius) and holds the post, and a profile ride follows the bar, not
//! the shoulders of the part. With no part, or with two or more, there
//! is no one part to take, and the stock stays: picking one of several
//! would be a guess. One door for the ribbon's quick-add and MCP
//! `add_operation` (#6882: the same request gives the same operation).
//!
//! A new 2D Contour cuts the outside of that one part (#6099): the closed
//! rim that is the outline of the whole part, as edge picks. The holes and
//! the pockets are left out; the user picks them. A part without such a rim
//! keeps the stock, as before. Picks are what every file and every older
//! build already reads, so the choice needs no word of its own in a file.
//!
//! Provenance: our own seed rule over this repo's model and stock-source
//! reads (`stock_source::judged`, decision 1094).

use flecs_ecs::prelude::World;

use crate::operation::{Height, HeightReference, KindInfo, OpParams, OpType, Section, SrcRef};
use crate::model;

/// The source of a new operation of kind `kind` (an index into
/// `KindInfo::ALL`) in the active setup: the one part for a turning kind,
/// its outside outline for a 2D Contour, else the stock.
#[must_use]
pub fn seed_source(world: &World, kind: usize) -> SrcRef {
    let Some(info) = KindInfo::ALL.get(kind) else { return SrcRef::Stock };
    if info.section == Section::Turning {
        return lone_part(world).map_or(SrcRef::Stock, SrcRef::Entity);
    }
    if info.ty != OpType::Contour {
        return SrcRef::Stock;
    }
    let setup = crate::setup::active(world);
    lone_part(world)
        .and_then(|part| crate::pick::outline_input::outside_outline(world, setup.as_deref(), &part))
        .map_or(SrcRef::Stock, SrcRef::Selection)
}

/// A new 2D Contour that starts with an outline cuts from the top of the
/// stock: where the stock stands over the model, a Top at the model would
/// take that skin and the first step in one pass. No other operation
/// changes, and only the seeded Top moves.
pub fn seed_outline_top(world: &World, src: &SrcRef, params: &mut OpParams) {
    let setup = crate::setup::active(world);
    let at = |r| Height::of(r, 0.0).z_for(world, setup.as_deref());
    if let (OpParams::Contour { top_z, tilt: None, .. }, SrcRef::Selection(_)) = (params, src)
        && *top_z == Height::of(HeightReference::TopOfModel, 0.0)
        && let (Some(model), Some(stock)) = (at(HeightReference::TopOfModel), at(HeightReference::TopOfStock))
        && stock > model
    {
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
    }
}

/// The one part of the document, `None` with no part or with several.
fn lone_part(world: &World) -> Option<String> {
    let skip = crate::stock_source::stock_only_model(world);
    let mut parts = model::model_entities(world)
        .into_iter()
        .filter(|(_, e)| crate::stock_source::judged(world, e, skip) && crate::stock_source::has_body(world, e));
    let (name, _) = parts.next()?;
    parts.next().is_none().then_some(name)
}
