//! Cancellable bulk edge selection over immutable pick graphs.
//! Provenance: CamCraft's feature graph and operation command queue.

use camcraft_app::pick::graph_cache::{EdgeInput, PreparedEdges};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

use super::*;
use camcraft_app::machining2d::Side;
use camcraft_app::operation::{self, OpParams};
use camcraft_app::pick::outline;

#[derive(Clone, Copy)]
struct Choice {
    level: f64,
    outside: bool,
    all: bool,
}

impl Choice {
    fn new(state: &State, op: &camcraft_app::schema::Operation, all: bool) -> Option<Self> {
        if !outline::takes_outline(&op.params) {
            return None;
        }
        let (height, outside) = match &op.params {
            OpParams::Contour { bottom_z, side, .. } => (*bottom_z, *side == Side::Outside),
            OpParams::Trace { bottom_z, .. } => (*bottom_z, false),
            OpParams::Chamfer2D { top_z, side, .. } => (*top_z, *side == Side::Outside),
            _ => return None,
        };
        let level =
            operation::resolve_height(&state.world, op.setup.as_deref(), Some(&op.src), height)?;
        Some(Self {
            level,
            outside,
            all,
        })
    }
}

pub(crate) struct PickNote {
    pub name: String,
    pub items: Vec<GeoSel>,
    pub text: String,
    pub walls: Vec<GeoSel>,
    pub proposed: bool,
}

pub(crate) fn outline_button(state: &State) -> bool {
    matches!(state.geo_pick, GeoPick::Face | GeoPick::Edge)
        && outline::takes_outline(&state.op_ui.params)
        && state.boundary_pick.is_none()
}

pub(crate) fn select_outlines(state: &mut State, all: bool) {
    state.last_pick_entry = None;
    start(state, state.op_ui.name.clone(), all);
}

struct Batch {
    bodies: Vec<PreparedEdges>,
    picks: Vec<GeoSel>,
    note: Option<String>,
    wall: Option<Result<outline::Wall, &'static str>>,
}

pub(crate) struct EdgeJob {
    name: String,
    doc: u64,
    selection: u64,
    mode: GeoPick,
    params: OpParams,
    source: operation::SrcRef,
    cancel: Arc<AtomicBool>,
    result: mpsc::Receiver<Batch>,
}

impl Drop for EdgeJob {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

fn collect(
    inputs: Vec<EdgeInput>,
    choice: Option<Choice>,
    face: Option<(GeoSel, [f64; 3])>,
    cancel: &AtomicBool,
) -> Option<Batch> {
    let mut batch = Batch {
        bodies: Vec::new(),
        picks: Vec::new(),
        note: None,
        wall: None,
    };
    let mut candidates = Vec::new();
    for input in inputs {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let body = input.prepare();
        let (name, graph, pose) = body.parts();
        if let Some((pick, contact)) = face {
            batch.wall = outline::wall(graph, pose, &pick, contact).transpose();
            batch.picks.push(pick);
            batch.bodies.push(body);
            return Some(batch);
        }
        if let Some(choice) = choice {
            candidates.extend(if choice.outside && !choice.all {
                body.exterior_rings()
            } else {
                outline::rings(name, graph, pose)
            });
            batch.bodies.push(body);
            continue;
        }
        for run in graph.runs() {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            if pick::is_feature_chain(graph, run) {
                batch.picks.push(GeoSel {
                    entity: name.to_owned(),
                    feature: camcraft_app::operation::FeatureSel::Chain(run.id),
                });
            }
        }
        batch.bodies.push(body);
    }
    if let Some(c) = choice {
        // A single depth schedule covers the entire result. Break ties
        // toward the higher rim, independent of model enumeration order.
        let z = candidates.iter().map(|r| r.z).min_by(|a,b| {
            (a - c.level).abs().total_cmp(&(b - c.level).abs()).then_with(|| b.total_cmp(a))
        });
        let mut count = 0;
        for ring in candidates {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            if c.all || z.is_some_and(|level| (ring.z - level).abs() <= outline::LEVEL) {
                batch.picks.extend(ring.picks);
                count += 1;
            }
        }
        let noun = if count == 1 { "outline" } else { "outlines" };
        batch.note = Some(match z {
            Some(level) if !c.all => format!("{count} {noun} at Z {level:.3}"),
            _ => format!("{count} {noun} at all levels"),
        });
    }
    Some(batch)
}

fn finish(state: &mut State, batch: Batch) {
    for body in batch.bodies {
        body.install();
    }
    if let Some(wall) = batch.wall {
        match wall {
            Ok(wall) => state.set_wall(wall),
            Err(why) => state.refuse(
                crate::state::ErrorScope::Operation,
                format!("geometry selection not updated: {why}"),
            ),
        }
        return;
    }
    if batch.note.is_some() && batch.picks.is_empty() {
        *state.status = "No closed outline found. Pick a horizontal face.".into();
        return;
    }
    let mut seen = std::collections::HashSet::new();
    let mut items = batch.picks;
    items.retain(|g| seen.insert((g.entity.clone(), g.feature.clone())));
    state.pick_note = batch.note.map(|text| PickNote {
        name: state.op_ui.name.clone(),
        items: items.clone(),
        text,
        walls: Vec::new(),
        proposed: false,
    });
    let name = state.op_ui.name.clone();
    if state.pick_note.is_some() {
        // A rim must land intact. Never salvage individual edges from
        // a rejected ring, which would leave a different, open cut.
        if state.op_ui.src_kind != 2 || state.op_ui.geo != items {
            state.pending.push_back(CommandKind::SetOperationGeometry { name, items });
        }
    } else {
        apply(state, name, "edge", items);
    }
}

pub(super) fn start(state: &mut State, name: String, all: bool) {
    request(state, name, all, None);
}

pub(crate) fn face_click(state: &mut State, pick: GeoSel, at: [f64; 3]) {
    state.last_pick_entry = None;
    request(state, state.op_ui.name.clone(), false, Some((pick, at)));
}

fn request(state: &mut State, name: String, all: bool, face: Option<(GeoSel, [f64; 3])>) {
    state.edge_job = None;
    let Some(op) = model::find_by_name(&state.world, &name)
        .and_then(|e| model::operation_of(&state.world, &e))
    else {
        return;
    };
    let op = state.drafted_operation(&name, op);
    let face = face.map(|(pick, at)| {
        let pose = model::find_by_name(&state.world, &pick.entity)
            .and_then(|e| camcraft_app::setup_align::pose_in(&state.world, &e, op.setup.as_deref()))
            .unwrap_or_default();
        let contact = outline::setup_contact(&state.world, &pick, pose, at);
        (pick, contact)
    });
    let choice = if face.is_none() {
        Choice::new(state, &op, all)
    } else {
        None
    };
    if face.is_none() && outline::takes_outline(&op.params) && choice.is_none() {
        *state.status = "Set the operation height first or pick a flat face.".into();
        return;
    }
    // A named model or a set of picks confines Select all. With
    // no source, EdgeInput supplies the visible parts of the setup.
    let mut sources = std::collections::HashSet::new();
    if choice.is_some() {
        match &op.src {
            operation::SrcRef::Entity(name) if !name.is_empty() => { sources.insert(name.as_str()); }
            operation::SrcRef::Selection(items) => sources.extend(items.iter().map(|p| p.entity.as_str())),
            _ => {}
        }
    }
    let inputs = EdgeInput::visible(&state.world, op.setup.as_deref(), |n| {
        state.hidden_in_view(n) || (!sources.is_empty() && !sources.contains(n)) || face.as_ref().is_some_and(|(p, _)| p.entity != n)
    });
    if inputs.is_empty()
        && let Some((pick, _)) = face
    {
        crate::interact::queue_feature_pick_as(state, pick, false, false);
        return;
    }
    let cancel = Arc::new(AtomicBool::new(false));
    if inputs
        .iter()
        .fold(0usize, |n, i| n.saturating_add(i.facets()))
        <= 512
    {
        if let Some(batch) = collect(inputs, choice, face, &cancel) {
            finish(state, batch);
        }
        return;
    }
    let (tx, result) = mpsc::channel();
    let job = EdgeJob {
        name,
        doc: state.doc_version,
        selection: state.selection_version,
        mode: state.geo_pick,
        params: state.op_ui.params.clone(),
        source: state.op_ui.src(),
        result,
        cancel: cancel.clone(),
    };
    match std::thread::Builder::new()
        .name("select edges".into())
        .spawn(move || {
            if let Some(batch) = collect(inputs, choice, face, &cancel) {
                let _ = tx.send(batch);
            }
        }) {
        Ok(_) => state.edge_job = Some(job),
        Err(e) => *state.status = format!("Could not start edge selection: {e}"),
    }
}

pub(crate) fn poll(state: &mut State, cancel: bool) {
    let Some(job) = state.edge_job.take() else {
        return;
    };
    if cancel
        || state.doc_version != job.doc
        || state.selection_version != job.selection
        || state.op_ui.name != job.name
        || state.geo_pick != job.mode
        || state.op_ui.params != job.params
        || state.op_ui.src() != job.source
        || state.boundary_pick.is_some() && outline::takes_outline(&job.params)
    {
        *state.status = "Edge selection cancelled".into();
        return;
    }
    match job.result.try_recv() {
        Ok(batch)
            if batch
                .bodies
                .iter()
                .all(|b| !state.hidden_in_view(b.parts().0)) =>
        {
            finish(state, batch)
        }
        Ok(_) => *state.status = "The view changed. Select again.".into(),
        Err(mpsc::TryRecvError::Empty) => state.edge_job = Some(job),
        Err(mpsc::TryRecvError::Disconnected) => {
            *state.status = "Edge selection stopped. Pick a flat face.".into()
        }
    }
}
