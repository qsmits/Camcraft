//! Shared preview and release path, based on CamCraft's collector and command rules.
use super::{Mods, feature_routed, inside_viewport, op_pick_locked, ray_at};
use crate::pick_collectors::{Collector as C, current};
use crate::state::{CommandKind, GeoPick, HoverHit, State};
use camcraft_app::{model, operation, pick};

#[derive(Clone, Copy)]
pub(crate) enum Mark {
    Point([f64; 3]),
    Axis([f32; 2], [f32; 2]),
}

#[derive(Default)]
pub(crate) struct Preview {
    pub mark: Option<Mark>,
    /// The walls whose outline a click takes, the one under the pointer too.
    pub walls: Vec<operation::GeoSel>,
    memo: Option<(Key, Option<Light>)>,
    #[cfg(test)]
    pub builds: usize,
}

#[derive(Clone)]
pub(crate) enum Light {
    Feature(HoverHit),
    /// A wall under the pointer, and all walls of its outline.
    Outline(HoverHit, Vec<operation::GeoSel>),
    Point([f64; 3]),
}

#[derive(PartialEq)]
pub(crate) enum Probe {
    /// A pick, the facet under the pointer, and whether it adds or removes.
    Geometry(operation::GeoSel, usize, bool),
    /// The wall under the pointer and the rim that its contact point gives.
    Outline(operation::GeoSel, usize, Vec<operation::GeoSel>),
    Hole(HoleHit),
    StartHole(HoleHit, Option<HoleHit>),
    Sheet([f64; 2], f64, f64),
}

// A feature may span several facets. Retain the actual hit within the
// current ordered mesh as well as the stable feature name.
type HoleHit = (String, Option<operation::FeatureSel>, usize, [f64; 3]);

#[derive(PartialEq)]
struct Key {
    revision: [u64; 5],
    setup: Option<String>,
    operation: String,
    input: Probe,
}

/// Memoize recognition and command validation only for display.
pub(crate) fn cached(state: &mut State, input: Probe, probe: impl FnOnce(&State) -> Option<Light>) {
    let key = Key {
        revision: [
            state.history.revision().get(),
            state.doc_version,
            operation::display_revision(&state.world),
            model::geometry_revision(),
            model::model_revision(),
        ],
        setup: camcraft_app::setup::active(&state.world),
        operation: state.op_ui.name.clone(),
        input,
    };
    let light = if let Some((old, light)) = &state.pick_preview.memo
        && *old == key
    {
        light.clone()
    } else {
        let _span = crate::frame_cost::span("ui/viewport.pick_preview");
        #[cfg(test)]
        {
            state.pick_preview.builds += 1;
        }
        let light = probe(state);
        state.pick_preview.memo = Some((key, light.clone()));
        light
    };
    match light {
        Some(Light::Feature(hit)) => state.hover = Some(hit),
        Some(Light::Outline(hit, walls)) => {
            state.hover = Some(hit);
            state.pick_preview.walls = walls;
        }
        Some(Light::Point(at)) => state.pick_preview.mark = Some(Mark::Point(at)),
        None => {}
    }
}

pub(crate) fn pick_armed(state: &State) -> bool {
    state.look_at_armed
        || state.look_at_plane_armed
        || current(state).is_some()
        || (!state.op_ui.name.is_empty() && state.geo_pick != GeoPick::Model && !op_pick_locked(state))
}

pub(crate) fn cancel_armed_pick(state: &mut State) -> bool {
    if !pick_armed(state) {
        return false;
    }
    state.clear_pick_highlight();
    if state.look_at_armed || state.look_at_plane_armed {
        crate::look_at::arm(state, false);
        return true;
    }
    match current(state) {
        Some(C::Axis) => crate::axis_pick::disarm(state),
        Some(C::Plane) => crate::plane_pick::pause(state),
        Some(C::Wcs) => crate::wcs_pick::pause(state),
        Some(C::Points) => crate::points_pick::disarm(state),
        Some(C::Cylinder) => crate::cylinder_pick::pause(state),
        Some(C::Origin) => crate::origin_pick::pause(state),
        Some(C::Locate) => crate::locate_pick::disarm(state),
        Some(C::ModelAlign) => {
            crate::model_align_pick::cancel(state);
            return true;
        }
        Some(C::TiltFace) => crate::tilt_face_pick::stop(state),
        Some(C::StartExit) => crate::start_exit_pick::disarm(state),
        Some(C::HolePick) => crate::hole_pick::disarm(state),
        Some(C::SheetTabs) => crate::sheet_tab_pick::disarm(state),
        Some(C::Text) => {
            if let Some(text) = &mut state.sketch_ui.text {
                text.picking = false;
            }
        }
        Some(C::WireSync) => crate::wire_sync_pick::disarm(state),
        Some(C::StartHoles) => crate::start_hole_pick::disarm(state),
        Some(C::WcsAnchor) => state.wcs_ui.pick_anchor = false,
        Some(C::WcsCircle) => state.wcs_ui.pick_circle = false,
        Some(C::Boundary) => state.boundary_pick = None,
        Some(C::Measure) => {
            crate::measure_pick::disarm(state);
            return true;
        }
        None => {}
    }
    state.geo_pick = GeoPick::Model;
    *state.status = "Stopped picking".into();
    true
}

#[cfg(test)]
pub(crate) fn update_hover(state: &mut State, p: [f32; 2], held: bool) {
    update_hover_with_mods(state, p, held, Mods::default());
}

pub(crate) fn update_hover_with_mods(state: &mut State, p: [f32; 2], held: bool, mods: Mods) {
    if state.drag.is_none() && !held && state.viewport_hot && inside_viewport(state, p) {
        visit(state, p, Mods { double: false, ..mods }, false);
    } else {
        state.clear_pick_highlight();
    }
}

pub(crate) fn pick_at(state: &mut State, p: [f32; 2], mods: Mods) -> bool {
    visit(state, p, mods, true)
}

fn visit(state: &mut State, p: [f32; 2], mods: Mods, click: bool) -> bool {
    state.clear_pick_highlight();
    if state.look_at_plane_armed {
        let axis = crate::look_at_plane::pick(state, p);
        if click {
            crate::look_at_plane::click(state, p);
        }
        state.pick_preview.mark = axis.map(|m| Mark::Axis(m.from, m.to));
        return state.pick_preview.mark.is_some();
    }
    if state.look_at_armed {
        state.hover = crate::look_at::hit(state, p).map(|(_, hit)| hit);
        if click {
            crate::look_at::click(state, p);
        }
        return state.hover.is_some();
    }
    if op_pick_locked(state) {
        if click {
            *state.status = "picking is off - open the Geometry tab to change the selection".into();
        }
        return false;
    }
    if crate::start_hole_pick::collecting(state) {
        return crate::start_hole_pick::visit(state, p, click);
    }
    if let Some(taken) = crate::wcs_circle_pick::visit(state, p, click) {
        return taken;
    }
    if feature_routed(state) {
        return crate::feature_click::visit(state, p, mods, click);
    }
    let Some((origin, dir)) = ray_at(state, p) else { return false };
    let hit = pick::first_hit_f(&state.world, origin, dir, |name| state.hidden_in_view(name));
    let (hit, facet) = crate::machined::filter_hit_facet(state, origin, dir, hit);
    state.hover_mesh = facet;
    state.hover = hit.map(|(entity, facet, _)| HoverHit {
        entity,
        facet,
        feature: None,
    });
    if click {
        let hit = state.hover.as_ref().map(|h| h.entity.clone());
        state.remember_selection_for_undo(hit.as_deref());
        *state.status = hit
            .as_ref()
            .map_or_else(|| "no model under the cursor".into(), |name| format!("selected {name}"));
        state.pending.push_back(CommandKind::Select(hit));
    }
    true
}
