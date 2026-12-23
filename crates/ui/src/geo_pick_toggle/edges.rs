//! Cancellable bulk edge selection over immutable pick graphs.
//! Provenance: CamCraft's feature graph and operation command queue.

use camcraft_app::pick::graph_cache::{EdgeInput, PreparedEdges};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

use super::*;

struct Batch {
    bodies: Vec<PreparedEdges>,
    picks: Vec<GeoSel>,
}

pub(crate) struct EdgeJob {
    name: String,
    doc: u64,
    mode: GeoPick,
    cancel: Arc<AtomicBool>,
    result: mpsc::Receiver<Batch>,
}

impl Drop for EdgeJob {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

fn collect(inputs: Vec<EdgeInput>, cancel: &AtomicBool) -> Option<Batch> {
    let mut batch = Batch {
        bodies: Vec::new(),
        picks: Vec::new(),
    };
    for input in inputs {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let body = input.prepare();
        let (name, graph, _) = body.parts();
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
    Some(batch)
}

fn finish(state: &mut State, batch: Batch) {
    for body in batch.bodies {
        body.install();
    }
    apply(state, state.op_ui.name.clone(), "edge", batch.picks);
}

pub(super) fn start(state: &mut State, name: String) {
    let Some(op) = model::find_by_name(&state.world, &name)
        .and_then(|e| model::operation_of(&state.world, &e))
    else {
        return;
    };
    let inputs = EdgeInput::visible(&state.world, op.setup.as_deref(), |n| {
        state.hidden_in_view(n)
    });
    let cancel = Arc::new(AtomicBool::new(false));
    if inputs
        .iter()
        .fold(0usize, |n, i| n.saturating_add(i.facets()))
        <= 512
    {
        if let Some(batch) = collect(inputs, &cancel) {
            finish(state, batch);
        }
        return;
    }
    let (tx, result) = mpsc::channel();
    let job = EdgeJob {
        name,
        doc: state.doc_version,
        mode: state.geo_pick,
        result,
        cancel: cancel.clone(),
    };
    match std::thread::Builder::new()
        .name("select edges".into())
        .spawn(move || {
            if let Some(batch) = collect(inputs, &cancel) {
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
        || state.op_ui.name != job.name
        || state.geo_pick != job.mode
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
