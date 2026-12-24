//! Build the immutable viewport indexes and edge runs on the compute pool.
//! Provenance: CamCraft mounted feature graph and source partition laws.

use std::cell::RefCell;
use std::sync::{Arc, Weak, mpsc};

use super::{ARCS, EDGES, MESHES, POINTS, Tree, Triangle, feature_tree, index, mesh_tree};
use crate::pick::{FeatureGraph, SourcePartition, feature_graph_in, graph_cache};

struct Prepared {
    mesh: Tree,
    graph: Arc<FeatureGraph>,
    features: [Option<Tree>; 3],
}

impl Prepared {
    fn build(tris: &[Triangle], part: Option<&SourcePartition>, graph: Option<Arc<FeatureGraph>>) -> Self {
        let graph = graph.unwrap_or_else(|| Arc::new(feature_graph_in(tris, part)));
        let _ = graph.runs();
        let sizes = [graph.points.len(), graph.arcs.len(), graph.edges.len()];
        let features = std::array::from_fn(|i| (sizes[i] > 64).then(|| feature_tree(&graph, sizes[i], i)));
        Self { mesh: mesh_tree(tris), graph, features }
    }

    fn land(self, tris: &Arc<[Triangle]>, part: Option<&SourcePartition>) {
        crate::model::remember_features(tris, &self.graph.features);
        MESHES.with(|cache| index(cache, tris, || self.mesh));
        let current = graph_cache::shared(tris, part);
        if current.is_none() {
            graph_cache::install(tris, part, &self.graph);
        }
        // A click can have populated the cache while the job was in flight.
        // Never attach result offsets to another graph allocation.
        if current.is_some_and(|g| !Arc::ptr_eq(&g, &self.graph)) {
            return;
        }
        // The resolver memo is thread-local. Mount the worker's index on
        // the document thread only for the graph that won the landing.
        self.graph.share_chains();
        for (tree, cache) in self.features.into_iter().zip([&POINTS, &ARCS, &EDGES]) {
            if let Some(tree) = tree {
                cache.with(|entries| index(entries, &self.graph, || tree));
            }
        }
    }
}

struct Pending {
    mesh: Weak<[Triangle]>,
    source: Option<SourcePartition>,
    result: Option<mpsc::Receiver<Prepared>>,
}

thread_local! {
    static JOBS: RefCell<Vec<Pending>> = const { RefCell::new(Vec::new()) };
}

/// Poll once per visible model. True defers hover until the indexes land.
/// Clicks and callers without a window can still pick synchronously.
pub fn prepare_picks(tris: &Arc<[Triangle]>, part: Option<&SourcePartition>) -> bool {
    if cfg!(target_arch = "wasm32") || tris.len() < 4096 {
        return false;
    }
    JOBS.with(|jobs| {
        let mut jobs = jobs.borrow_mut();
        jobs.retain(|job| job.mesh.strong_count() > 0);
        let mesh = Arc::downgrade(tris);
        if let Some(job) = jobs.iter_mut().find(|job| job.mesh.ptr_eq(&mesh)) {
            let same = match (&job.source, part) {
                (Some(a), Some(b)) => a.same(b),
                (None, None) => true,
                _ => false,
            };
            if same {
                let Some(rx) = &job.result else { return false };
                match rx.try_recv() {
                    Ok(prepared) => prepared.land(tris, part),
                    Err(mpsc::TryRecvError::Empty) => return true,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        tracing::warn!("viewport pick preparation stopped, using direct picks");
                    }
                }
                job.result = None;
                return false;
            }
            jobs.retain(|job| !job.mesh.ptr_eq(&mesh));
        }
        // Match the shared graph budget. Do not endlessly evict and
        // reschedule work for an assembly that exceeds the budget.
        if jobs.len() >= 32 {
            return false;
        }
        let (tx, rx) = mpsc::channel();
        let source = part.cloned();
        let graph = graph_cache::shared(tris, part);
        jobs.push(Pending { mesh: mesh.clone(), source: source.clone(), result: Some(rx) });
        rayon::spawn(move || {
            if let Some(tris) = mesh.upgrade()
                && let Ok(prepared) = std::panic::catch_unwind(|| Prepared::build(&tris, source.as_ref(), graph))
            {
                let _ = tx.send(prepared);
            }
        });
        true
    })
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn landing_a_prepared_graph_shares_its_chain_index_with_the_document() {
    use crate::geometry::{Point3, cube};
    use crate::model;

    let tris = cube(Point3::ZERO, Point3::new(13.0, 11.0, 7.0)).facets;
    let input = Arc::clone(&tris);
    let prepared = std::thread::spawn(move || Prepared::build(&input, None, None)).join().expect("worker");
    let graph = Arc::clone(&prepared.graph);
    let run = graph.runs().first().expect("edge run");
    let before = model::chain_walks();
    prepared.land(&tris, None);
    let features = model::features_of_shared(&tris);
    let resolved = model::resolve_chain(&features, run.id).expect("prepared run");
    assert_eq!(resolved.edges, run.edges);
    assert_eq!(model::chain_walks(), before, "the document must reuse the worker's index");
}
