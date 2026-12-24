//! Preview the same rim as a wall click, using CamCraft's pick graph.
use super::*;
use camcraft_app::pick::{self, outline};
use std::sync::mpsc;

#[derive(Default)]
pub(super) struct Preview {
    hit: Option<(crate::state::HoverHit, [f64; 3])>,
    last: Option<(Request, Vec<GeoSel>)>,
    pending: Option<(Request, mpsc::Receiver<Vec<GeoSel>>)>,
}

#[derive(PartialEq)]
struct Request {
    key: Key,
    at: [f64; 3],
    pose: Location,
}

pub(crate) fn remember(state: &State, contact: Option<[f64; 3]>) {
    lock(state).wall.hit = state.hover.clone().zip(contact);
}

pub(crate) fn pending(state: &State) -> bool {
    lock(state).wall.pending.is_some()
}

pub(super) fn picks(state: &State, pick: Option<GeoSel>) -> Vec<GeoSel> {
    {
        let slot = &mut lock(state).wall;
        if let Some((old, rx)) = slot.pending.take() {
            match rx.try_recv() {
                Ok(items) => slot.last = Some((old, items)),
                Err(mpsc::TryRecvError::Empty) => slot.pending = Some((old, rx)),
                Err(mpsc::TryRecvError::Disconnected) => {}
            }
        }
    }
    let Some(pick) = pick else { return Vec::new() };
    if state.geo_pick != crate::state::GeoPick::Face
        || !crate::geo_pick_toggle::outline_button(state)
        || !matches!(pick.feature, FeatureSel::Face(_) | FeatureSel::Patch(_))
    {
        return vec![pick];
    }
    let at = lock(state)
        .wall
        .hit
        .as_ref()
        .and_then(|(hit, at)| (Some(hit) == state.hover.as_ref()).then_some(*at));
    let Some(at) = at else { return vec![pick] };
    let Some(e) = model::find_by_name(&state.world, &pick.entity) else {
        return Vec::new();
    };
    let Some(op) = model::find_by_name(&state.world, &state.op_ui.name)
        .and_then(|op| model::operation_of(&state.world, &op))
    else {
        return vec![pick];
    };
    let pose = camcraft_app::setup_align::pose_in(&state.world, &e, op.setup.as_deref())
        .unwrap_or_default();
    let at = outline::setup_contact(&state.world, &pick, pose, at);
    let req = Request {
        key: Key::of(state, vec![pick.clone()]),
        at,
        pose,
    };
    {
        let slot = &mut lock(state).wall;
        if let Some((old, items)) = &slot.last
            && old == &req
        {
            return items.clone();
        }
        if slot.pending.is_some() {
            return Vec::new();
        }
    }
    let Some(graph) = pick::graph_of(&state.world, &pick.entity) else {
        return vec![pick];
    };
    let large = graph.features.facet_face.len() > 512;
    let resolve = move || match outline::wall(&graph, pose, &pick, at) {
        Ok(Some(wall)) => [wall.picks(), wall.highlights()].concat(),
        Ok(None) => vec![pick],
        Err(_) => Vec::new(),
    };
    if large {
        let (tx, rx) = mpsc::channel();
        if std::thread::Builder::new()
            .name("wall preview".into())
            .spawn(move || {
                let _ = tx.send(resolve());
            })
            .is_ok()
        {
            lock(state).wall.pending = Some((req, rx));
        }
        Vec::new()
    } else {
        let items = resolve();
        lock(state).wall.last = Some((req, items.clone()));
        items
    }
}
