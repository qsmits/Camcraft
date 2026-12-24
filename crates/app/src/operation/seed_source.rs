//! The source of a NEW operation that a surface creates with nothing
//! picked. A turning kind cuts the part: its last pass stands on the part's
//! own face or profile, and the finish law compares it with the source. With
//! the raw bar as the source, a Facing down to the part's top is "a cut into
//! the model" by the whole allowance and is refused.
//! Provenance: our own default over this repository's own operation registry.

use flecs_ecs::prelude::World;

use super::kinds::Section;
use super::{OpType, SrcRef};
use crate::model;

/// The one part of the document for a turning `kind`; the stock for each
/// other kind, and where the document has no part or several.
#[must_use]
pub fn seed_source(world: &World, kind: OpType) -> SrcRef {
    if kind.info().section != Section::Turning {
        return SrcRef::Stock;
    }
    let skip = crate::stock_source::stock_only_model(world);
    let mut parts = model::model_entities(world)
        .into_iter()
        .filter(|(_, e)| crate::stock_source::judged(world, e, skip) && crate::stock_source::has_body(world, e));
    match (parts.next(), parts.next()) {
        (Some((name, _)), None) => SrcRef::Entity(name),
        _ => SrcRef::Stock,
    }
}
