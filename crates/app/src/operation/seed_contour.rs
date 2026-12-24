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
/// the proposal uses the model's outside at each depth instead.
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

/// The whole source retains its ordinary section under an open
/// boundary or on the Inside. Face picks have their own test below.
pub(super) fn outside_only(op: &crate::schema::Operation) -> bool {
    op.area.outside_outline_only
        && op.area.open.is_none()
        && matches!(op.src, SrcRef::Entity(_))
        && matches!(op.params, super::OpParams::Contour {
            side: crate::machining2d::Side::Auto | crate::machining2d::Side::Outside, ..
        })
}

/// A top face gives the same exterior as the unpicked model. A floor,
/// wall, edge or set of separate picks keeps all its own rings. Keep
/// Side Auto's full material check, including its mixed-side refusal.
pub(super) fn picked_geometry(
    world: &World,
    setup: Option<&str>,
    items: &[GeoSel],
    params: &super::OpParams,
    area: &super::AreaControls,
) -> Result<super::selection::SelectionGeometry, crate::machining2d::GenError> {
    use crate::machining2d::{AutoSide, Side, contour_source_region};
    let (loops, runs, side) = super::selection::selection_geometry_impl(world, setup, items, params, None)?;
    if area.outside_outline_only && area.open.is_none() && loops.len() > 1 && runs.is_empty()
        && matches!(params, super::OpParams::Contour { side: Side::Auto | Side::Outside, tilt: None, .. })
        && matches!(side, AutoSide::Outside)
        && let [pick @ GeoSel { feature: FeatureSel::Face(_), .. }] = items
        && pick.entity != crate::setup::stock_entity_name(world, setup)
        && let Ok((lo, hi)) = super::selection_z_range(world, setup, &SrcRef::Selection(items.to_vec()))
        && hi - lo <= 1e-6
        && let Ok((_, top)) = super::selection_z_range(world, setup, &SrcRef::Entity(pick.entity.clone()))
        && (top - hi).abs() <= 1e-6
    {
        let region = contour_source_region(crate::geo2d::Region::new(loops)?, true)?;
        return Ok((region.loops().to_vec(), runs, side));
    }
    Ok((loops, runs, side))
}
