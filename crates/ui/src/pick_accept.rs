//! Side-effect-free preview of CamCraft's pick commands and draft receivers.
//! A release always runs the real receiver, including its diagnostics.
use crate::interact::{Light, Mods, Probe, cached};
use crate::pick_collectors::{Collector as C, current};
use crate::state::{BoundaryPick, State};
use camcraft_app::commands::SetOperationGeometry;
use camcraft_app::model;
use camcraft_app::operation::{self, BoundaryShape, FeatureSel, GeoSel, SrcRef};
use camcraft_app::pick::{self, FeaturePick};

/// Hit-testing and delivery use the same owner. Refused clicks still go
/// through the receiver so its field feedback and recovery actions survive.
pub(super) fn route(state: &mut State, found: &FeaturePick, sel: Option<FeatureSel>, ask: super::Ask, mods: Mods, click: bool) -> bool {
    let owner = current(state);
    let hit = super::hover_of(found, sel.clone());
    if owner == Some(C::HolePick) {
        if click {
            let count = state.pending.len();
            crate::hole_pick::take(state, found);
            if state.pending.len() == count {
                return false;
            }
            state.hover = Some(hit);
        } else if crate::hole_pick::clean(state) {
            let input = Probe::Hole((found.entity.clone(), sel, hit.facet, found.at));
            cached(state, input, |s| {
                crate::hole_pick::prepare(s, found).ok().map(|_| Light::Feature(hit))
            });
        }
        return state.hover.is_some();
    }
    if owner == Some(C::StartExit) {
        let valid = state
            .op_ui
            .start_exit_pick
            .is_some_and(|role| crate::start_exit_pick::point(state, found, role).is_ok());
        if click {
            crate::start_exit_pick::take(state, found);
        }
        state.hover = valid.then_some(hit);
        return valid;
    }
    if owner == Some(C::Text) {
        let valid = state.text_pick_point(found.at).is_some();
        if click {
            state.take_text_pick(found.at);
        }
        state.hover = valid.then_some(hit);
        return valid;
    }
    let Some(feature) = (if click {
        super::named_or_body_only(state, &found.entity, sel, ask.noun())
    } else {
        sel
    }) else {
        return false;
    };
    let pick = GeoSel {
        entity: found.entity.clone(),
        feature,
    };
    let point = || {
        matches!(pick.feature, FeatureSel::Vertex(_))
            || (matches!(pick.feature, FeatureSel::Chain(_)) && pick::centre_point(&state.world, &pick).is_ok())
    };
    type Receiver = fn(&mut State, GeoSel);
    let (valid, take): (bool, Receiver) = match owner {
        Some(C::Measure) => (pick::measure::read(&state.world, &pick).is_ok(), crate::measure_pick::take),
        Some(C::Locate) => (
            state
                .locate_pick
                .as_ref()
                .is_some_and(|d| crate::locate_pick::accepts(state, d, &pick).is_ok()),
            crate::locate_pick::take,
        ),
        Some(C::WireSync) => (crate::wire_sync_pick::point(state, &pick).is_ok(), crate::wire_sync_pick::take),
        Some(C::Points) => (
            state.points_pick.as_ref().is_some_and(|d| d.picks.len() < 3) && point(),
            crate::points_pick::take,
        ),
        Some(C::Axis) => (
            state.axis_pick.as_ref().is_some_and(|d| {
                d.picking.is_some_and(|a| match d.by(a) {
                    crate::axis_pick::AxisBy::Points => point(),
                    crate::axis_pick::AxisBy::Edge => matches!(pick.feature, FeatureSel::Chain(_)),
                })
            }),
            crate::axis_pick::take,
        ),
        Some(C::Plane) => (matches!(pick.feature, FeatureSel::Face(_)), crate::plane_pick::take),
        Some(C::Cylinder) => (
            matches!(pick.feature, FeatureSel::Face(_) | FeatureSel::Patch(_)),
            crate::cylinder_pick::take,
        ),
        Some(C::ModelAlign) => (
            crate::model_align_pick::live(state)
                .is_some_and(|d| pick::model_face_pick(&state.world, &d.model, std::slice::from_ref(&pick)).is_ok()),
            crate::model_align_pick::take,
        ),
        Some(C::TiltFace) => (crate::tilt_face_pick::solve(state, &pick).is_ok(), crate::tilt_face_pick::take),
        Some(C::Origin) => (matches!(pick.feature, FeatureSel::Vertex(_)), crate::origin_pick::take),
        Some(C::Wcs) => (true, crate::wcs_pick::take),
        None | Some(C::WcsAnchor | C::Boundary) => {
            if click {
                let count = state.pending.len();
                let done = state.history.revision();
                let drafted = owner == Some(C::Boundary) && boundary(state, &pick, mods);
                super::operation_pick(state, &found.target, pick, found.at, mods);
                // A wall is taken at once, or by the worker on a large model.
                let outline = state.edge_job.is_some() || state.history.revision() != done;
                if drafted || outline || state.pending.len() > count {
                    state.hover = Some(hit);
                }
            } else if !state.axis_rows_shown && !state.op_ui.name.is_empty() {
                if owner == Some(C::Boundary) {
                    state.hover = boundary(state, &pick, mods).then_some(hit);
                } else {
                    let wall = if super::takes_outline(state, &found.target, mods) {
                        wall_at(state, &pick, found.at)
                    } else {
                        Ok(None)
                    };
                    match wall {
                        Ok(Some(wall)) => cached(state, Probe::Outline(pick, hit.facet, wall.picks().to_vec()), |s| {
                            SetOperationGeometry::on_wall(&s.world, &s.op_ui.name, &wall)
                                .is_ok()
                                .then(|| Light::Outline(hit, wall.highlights().to_vec()))
                        }),
                        Ok(None) => {
                            let input = Probe::Geometry(pick.clone(), hit.facet, mods.command || mods.shift);
                            cached(state, input, |s| geometry(s, pick, mods).then_some(Light::Feature(hit)));
                        }
                        Err(_) => {}
                    }
                }
            }
            return state.hover.is_some();
        }
        Some(C::StartExit | C::Text | C::HolePick | C::SheetTabs | C::WcsCircle | C::StartHoles) => return false,
    };
    state.hover = valid.then_some(hit);
    if click {
        take(state, pick);
    }
    valid
}

/// What a plain click at `at` on a face takes: the rim below that point when
/// the face is a wall. An open or forked rim is an error and lights nothing.
fn wall_at(state: &State, pick: &GeoSel, at: [f64; 3]) -> Result<Option<pick::outline::Wall>, &'static str> {
    let setup = model::find_by_name(&state.world, &state.op_ui.name)
        .and_then(|e| model::with_operation(&state.world, &e, |op| op.setup.clone()))
        .flatten();
    pick::outline::wall_of(&state.world, setup.as_deref(), pick, at)
}

fn geometry(state: &State, pick: GeoSel, mods: Mods) -> bool {
    let name = &state.op_ui.name;
    let mut items = Vec::new();
    if mods.command || mods.shift {
        if let Some(SrcRef::Selection(previous)) = model::find_by_name(&state.world, name)
            .and_then(|e| model::operation_of(&state.world, &e))
            .map(|op| op.src)
        {
            items = previous;
        }
        if let Some(i) = crate::edge_pick::toggle_index(state, &items, &pick) {
            items.remove(i);
            return items.is_empty() || SetOperationGeometry::new(&state.world, name, items).is_ok();
        }
    }
    crate::pick_overlap::fold(&state.world, items, &pick).is_ok_and(|items| SetOperationGeometry::new(&state.world, name, items).is_ok())
}

fn boundary(state: &State, pick: &GeoSel, mods: Mods) -> bool {
    if state.op_ui.name.is_empty() || matches!(pick.feature, FeatureSel::Vertex(_)) {
        return false;
    }
    let area = &state.op_ui.area;
    let toggle = mods.shift || mods.command;
    let picks = match state.boundary_pick {
        Some(BoundaryPick::DoNotTouch) => {
            let src = model::find_by_name(&state.world, &state.op_ui.name)
                .and_then(|e| model::operation_of(&state.world, &e))
                .map(|op| op.src);
            if operation::avoid_overlap_issue(&state.world, std::slice::from_ref(pick), src.as_ref(), area).is_some() {
                return false;
            }
            if area.do_not_touch.picks.contains(pick) {
                return toggle;
            }
            &area.do_not_touch.picks
        }
        Some(BoundaryPick::Extra(i)) => {
            let Some(BoundaryShape::Picks(list)) = area.extra.get(i).map(|entry| &entry.shape) else {
                return false;
            };
            list
        }
        Some(BoundaryPick::Open) => {
            let Some(open) = &area.open else { return true };
            &open.picks
        }
        _ => return true,
    };
    (!toggle && state.boundary_pick != Some(BoundaryPick::DoNotTouch))
        || picks.contains(pick)
        || crate::pick_overlap::fold(&state.world, picks.clone(), pick).is_ok()
}
