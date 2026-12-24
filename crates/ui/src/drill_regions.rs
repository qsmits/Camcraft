//! Display-only Drill regions, published between scenes. Provenance:
//! the frame memo's fill identity and CamCraft's Drill projection.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, mpsc};
use camcraft_app::geo2d::{GeoError, Point2, Region};
use camcraft_app::operation::{self, DrillPreview, OpParams};
use camcraft_app::schema::Operation;
use crate::state::State;

type Triangles = Arc<Vec<[Point2; 3]>>;
// A failed projection has no outline. A failed fill still has one.
// Empty but successful regions have an Ok result with no triangles.
type Fill = Option<(Region, Result<Triangles, GeoError>)>;

enum Failure {
    Projection,
    Fill,
    Worker,
}

struct Entry {
    revision: (u64, u64),
    source: Arc<DrillPreview>,
    pending: Option<mpsc::Receiver<Fill>>,
    region: Option<Region>,
    triangles: Triangles,
    id: u64,
    shown: bool,
    failure: Option<Failure>,
}

#[derive(Default)]
pub(crate) struct DrillRegions(Mutex<HashMap<String, Entry>>);

impl DrillRegions {
    fn entries(&self) -> std::sync::MutexGuard<'_, HashMap<String, Entry>> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Only publish before collection, so fill, outline and heights agree
    /// for the whole scene. A new request drops the previous receiver.
    pub(crate) fn begin(&self) {
        self.entries().retain(|name, entry| {
            if !std::mem::take(&mut entry.shown) {
                return false;
            }
            if let Some(rx) = &entry.pending {
                match rx.try_recv() {
                    Ok(Some((region, triangles))) => {
                        match triangles {
                            Ok(fill) => {
                                // An outline-only frame already used this id.
                                if entry.region.is_some() {
                                    entry.id = crate::frame_memo::next_id();
                                }
                                entry.triangles = fill;
                            }
                            Err(why) => {
                                entry.failure = Some(Failure::Fill);
                                diag_warn!("Drill preview fill failed for {name}: {why}");
                            }
                        }
                        entry.region = Some(region);
                    }
                    Ok(None) => {
                        entry.failure = Some(Failure::Projection);
                        diag_warn!("Drill preview projection failed for {name}.");
                    }
                    Err(mpsc::TryRecvError::Empty) => return true,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        entry.failure = Some(Failure::Worker);
                        diag_warn!("Drill preview worker stopped for {name}.");
                    }
                }
                entry.pending = None;
            }
            true
        });
    }

    pub(crate) fn pending(&self) -> bool {
        self.entries().values().any(|entry| entry.pending.is_some())
    }

    pub(crate) fn failed_operation(&self) -> Option<String> {
        self.entries().iter().filter_map(|(name, e)| (e.shown && e.failure.is_some()).then_some(name)).min().cloned()
    }

    pub(crate) fn triangles(&self, id: u64) -> Option<Triangles> {
        self.entries().values().find(|e| e.id == id).map(|e| Arc::clone(&e.triangles))
    }

    /// Outer None delegates to the ordinary resolver. An inner None
    /// leaves the live model and path visible without an out-of-date rim.
    pub(crate) fn read(&self, state: &State, name: &str, op: &Operation) -> Option<(Option<Region>, Option<u64>)> {
        if cfg!(target_arch = "wasm32") || !state.gen_jobs.background || !matches!(op.params, OpParams::Drill { .. }) {
            return None;
        }
        let revision = (state.history.revision().get(), operation::display_revision(&state.world));
        let mut entries = self.entries();
        if let Some(entry) = entries.get_mut(name) && entry.revision == revision {
            entry.shown = true;
            return Some((entry.region.clone(), Some(entry.id)));
        }
        let Some(input) = DrillPreview::capture(&state.world, op) else {
            entries.remove(name);
            return None;
        };
        // A new revision retries a failure. Only a failed triangulation
        // leaves a known successful projection to show and reuse.
        let region = if let Some(entry) = entries.get_mut(name) && entry.source.same(&input) {
            match entry.failure {
                None => {
                    entry.shown = true;
                    entry.revision = revision;
                    return Some((entry.region.clone(), Some(entry.id)));
                }
                Some(Failure::Fill) => entry.region.take(),
                Some(Failure::Projection | Failure::Worker) => None,
            }
        } else {
            None
        };
        let _span = crate::frame_cost::span("region/queue");
        let (tx, rx) = mpsc::channel();
        let source = Arc::new(input);
        let projected = region.as_ref().map(|r| crate::frame_cost::time("region/reuse_projection", || r.clone()));
        source.prepare_with_projection(projected, move |region| {
            let _ = tx.send(region.map(|r| {
                let fill = r.triangles().map(Arc::new);
                (r, fill)
            }));
        });
        let id = crate::frame_memo::next_id();
        entries.insert(name.to_owned(), Entry {
            revision, source, pending: Some(rx), region: region.clone(), triangles: Arc::default(), id, shown: true, failure: None,
        });
        Some((region, Some(id)))
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn failed_drill_fill_keeps_only_the_matching_outline_while_retrying() {
    use camcraft_app::{model, operation::{OpType, SrcRef}};
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    state.gen_jobs.background = true;
    let e = model::find_by_name(&state.world, "Contour1").expect("seed operation");
    let mut op = model::operation_of(&state.world, &e).expect("definition");
    op.params = operation::seed_params(OpType::Drill.ordinal());
    op.src = SrcRef::Entity("Block".into());
    let cache = DrillRegions::default();
    let read = |s: &State| cache.read(s, "Drill1", &op).expect("preview");
    let (_, first) = read(&state);
    // Publish a real projection with a synthetic triangulation failure.
    let rim = DrillPreview::capture(&state.world, &op).expect("input").build().expect("outline");
    let fail_fill = || {
        let (tx, rx) = mpsc::channel();
        cache.entries().get_mut("Drill1").expect("queued").pending = Some(rx);
        tx.send(Some((rim.clone(), Err(GeoError::OutOfRange)))).expect("failed fill");
        cache.begin();
    };
    fail_fill();
    assert_eq!(read(&state), (Some(rim.clone()), first));
    assert_eq!(cache.failed_operation().as_deref(), Some("Drill1"));
    assert!(!cache.pending(), "no busy retry on unchanged input");

    state.history.clear();
    let (shown, retry) = read(&state);
    assert_eq!(shown, Some(rim.clone()));
    assert_ne!(retry, first);
    assert!(cache.pending());
    assert_eq!(read(&state), (shown, retry));
    fail_fill();
    assert_eq!(read(&state), (Some(rim), retry));
    let part = model::find_by_name(&state.world, "Block").expect("part");
    let mut pose = model::transform_of(&state.world, &part).expect("pose");
    pose.pos.x += 5.0;
    model::set_transform(&state.world, &part, pose);
    let (changed, next) = read(&state);
    assert!(changed.is_none(), "a moved part cannot use the old outline");
    assert_ne!(next, retry);
}
