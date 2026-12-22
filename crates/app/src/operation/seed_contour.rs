//! What a NEW 2D Contour cuts when nothing is picked (ops proposal O4,
//! provisional): the outside outline of the part, as its flat bottom face
//! when that face has no hole through it (one ring). Holes and pockets are
//! left out; the user adds them by picking. Side stays Auto, which reads the
//! material of a picked ring: outside for this one.
//!
//! Provenance: our own default over this repo's feature chains; that a
//! profile operation proposes the outline of the part is public CAM
//! practice, behaviour only.

use flecs_ecs::prelude::World;

use crate::model;

use super::{FeatureSel, GeoSel, SrcRef};

/// How far (mm) a face may stand from the lowest point of the part and
/// still be its bottom.
const BOTTOM_TOL: f64 = 1e-3;

/// The outline of `part` as a Contour's source: its bottom face (the flat
/// face at its lowest Z with the most area), when that face has one ring
/// only. A bottom with holes through it, or no flat bottom, gives `None`:
/// the Contour then waits for its picks (a hole is never cut unasked).
pub(super) fn from_outline(world: &World, part: &str) -> Option<SrcRef> {
    let entity = model::find_by_name(world, part)?;
    let features = model::features_of(world, &entity)?;
    let low = features.verts.iter().map(|p| p[2]).filter(|z| z.is_finite()).reduce(f64::min)?;
    let bottom = features
        .faces
        .iter()
        .filter(|f| f.normal[2].abs() > 1.0 - 1e-9 && f.area.is_finite() && f.area > 0.0)
        .filter(|f| ((f.offset / f.normal[2]) - low).abs() <= BOTTOM_TOL)
        .max_by(|a, b| a.area.total_cmp(&b.area))?;
    (bottom.loops.len() == 1).then(|| SrcRef::Selection(vec![GeoSel { entity: part.to_owned(), feature: FeatureSel::Face(bottom.id) }]))
}
