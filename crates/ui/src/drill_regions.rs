//! Display-only Drill regions, published between scenes. Provenance:
//! the frame memo's fill identity and CamCraft's Drill projection.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, mpsc};
use camcraft_app::geo2d::{Point2, Region};
use camcraft_app::operation::{self, DrillPreview, OpParams};
use camcraft_app::schema::Operation;
use crate::state::State;

type Triangles = Arc<Vec<[Point2; 3]>>;
type Fill = (Option<Region>, Triangles);

struct Entry {
    revision: (u64, u64),
    source: Arc<DrillPreview>,
    pending: Option<mpsc::Receiver<Fill>>,
    region: Option<Region>,
    triangles: Triangles,
    id: u64,
    shown: bool,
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
        self.entries().retain(|_, entry| {
            if !std::mem::take(&mut entry.shown) {
                return false;
            }
            if let Some(rx) = &entry.pending {
                match rx.try_recv() {
                    Ok((region, triangles)) => {
                        entry.region = region;
                        entry.triangles = triangles;
                    }
                    Err(mpsc::TryRecvError::Empty) => return true,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        crate::diag::warn("Drill preview stopped. No region was drawn.");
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
        if let Some(entry) = entries.get_mut(name) && entry.source.same(&input) {
            entry.shown = true;
            entry.revision = revision;
            return Some((entry.region.clone(), Some(entry.id)));
        }
        let _span = crate::frame_cost::span("region/queue");
        let (tx, rx) = mpsc::channel();
        let source = Arc::new(input);
        source.prepare(move |region| {
            let triangles = region.as_ref().and_then(|r| r.triangles().ok()).unwrap_or_default();
            let _ = tx.send((region, Arc::new(triangles)));
        });
        let id = crate::frame_memo::next_id();
        entries.insert(name.to_owned(), Entry {
            revision, source, pending: Some(rx), region: None, triangles: Arc::default(), id, shown: true,
        });
        Some((None, Some(id)))
    }
}
