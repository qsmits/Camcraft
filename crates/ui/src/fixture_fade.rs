//! With an operation selected or open, the fixtures (the vise, the
//! parallels) are drawn faded - translucent, in the stock pass - so the
//! stock as left (`stock_as_left`) can be seen through them from the Front
//! and Isometric views (flow walk 4: the vise body was an opaque grey wall).
//! A fixture an operation strikes keeps its opaque warning colour. Display
//! only: no document change, picking and the posted program read nothing here.
//! Provenance: our own design notes (flow v2 4.3).

use std::sync::Arc;

use camcraft_app::model;

use crate::shade_cache::ModelSrc;
use crate::state::State;
use crate::viewport::GpuPart;

/// The vertex class of a faded fixture: read by `fs_stock` (translucent
/// cool grey) and, like the incoming stock, drawn after the stock. The same
/// fill reads darker on a light ground, so that ground has its own class.
pub(crate) const FADED_CLASS: f32 = 5.0;
pub(crate) const FADED_CLASS_LIGHT: f32 = 6.0;

/// Whether a vertex class is a faded fixture's.
pub(crate) fn is_faded(class: f32) -> bool {
    (FADED_CLASS - 0.5..FADED_CLASS_LIGHT + 0.5).contains(&class)
}

type Sources = Vec<(usize, Arc<Vec<[f32; 3]>>)>;

/// `collect_parts`' result with the fixtures faded while an operation is
/// selected or open. A faded body leaves the shadow and occlusion bodies
/// (it is no longer an opaque model part), so their vertex order still lines up.
pub(crate) fn faded(state: &State, (mut parts, mut bodies, sources): (Vec<GpuPart>, Vec<ModelSrc>, Sources)) -> (Vec<GpuPart>, Vec<ModelSrc>, Sources) {
    if crate::stock_as_left::operation(state).is_none() {
        return (parts, bodies, sources);
    }
    let light = crate::egui_app::ground_ink::light_ground(crate::egui_app::theme::current().viewport);
    let class = if light { FADED_CLASS_LIGHT } else { FADED_CLASS };
    let struck = state.fixture_highlight();
    let shown = model::model_entities(&state.world).into_iter().filter(|(name, _)| !state.hidden_in_view(name));
    for (at, (name, entity)) in shown.enumerate() {
        if !model::is_fixture(&state.world, &entity) || struck.contains(&name) {
            continue;
        }
        let Some(part) = parts.get_mut(at).filter(|p| !p.stock && !p.verts.is_empty()) else { continue };
        part.stock = true;
        part.classes = vec![class; part.verts.len()];
        if let Some((_, verts)) = sources.iter().find(|(i, _)| *i == at) {
            bodies.retain(|b| !Arc::ptr_eq(&b.verts, verts));
        }
    }
    (parts, bodies, sources)
}

#[cfg(test)]
#[path = "fixture_fade_tests.rs"]
pub(crate) mod tests;
