//! The measurement of the incoming stock off the window's thread, for a
//! playback: on a job with many moves it takes seconds, and it is asked for in
//! the middle of the play, at the border into a setup that takes the stock
//! over. The playhead waits there (`play_precalc::holds_playhead`) and no stock
//! is drawn until the answer. One job at a time; a change of the document or
//! the end of the playback stops it.
//! Provenance: our own code, the pattern of `post_job::hold`.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use camcraft_app::document_copy::Staged;
use camcraft_app::posting::job::Watch;
use camcraft_app::setup_stock_view::{IncomingShape, incoming_shape_of_copy};
use camcraft_app::world::World;

use crate::incoming_view::Key;

type Shape = Result<IncomingShape, String>;

/// What the job says to the frame that asks.
pub(crate) enum Answer {
    Running,
    Done(Shape),
    /// The job cannot take this document: measure in the window.
    InWindow,
}

struct Running {
    key: Key,
    /// `None`: the document could not be copied.
    rx: Receiver<Option<Shape>>,
    watch: Arc<Watch>,
}

#[derive(Default)]
pub(crate) struct IncomingJob(Option<Running>);

impl IncomingJob {
    pub(crate) fn busy(&self) -> bool {
        self.0.is_some()
    }

    /// Stop the job, unless it is for the document version `keep`.
    pub(crate) fn stop(&mut self, keep: Option<u64>) {
        if let Some(run) = self.0.take_if(|run| keep != Some(run.key.2)) {
            run.watch.stop();
        }
    }

    /// The answer for `key`; the first ask starts the job.
    pub(crate) fn ask(&mut self, world: &World, key: &Key) -> Answer {
        if let Some(run) = self.0.as_ref().filter(|run| run.key == *key) {
            let got = match run.rx.try_recv() {
                Err(TryRecvError::Empty) => return Answer::Running,
                Ok(got) => got,
                // The worker ended without a word (a panic): it is a refusal.
                Err(TryRecvError::Disconnected) => Some(Err("the calculation stopped without a result (a bug; please report it)".to_owned())),
            };
            self.0 = None;
            return got.map_or(Answer::InWindow, Answer::Done);
        }
        self.stop(None);
        let staged = match Staged::of(world) {
            Ok(staged) => staged,
            Err(why) => {
                diag_warn!("the stock of {} is measured in the window: {}", key.0, why.cause);
                return Answer::InWindow;
            }
        };
        let (tx, rx) = mpsc::channel();
        let watch = Arc::new(Watch::default());
        let (seen, (setup, active, _)) = (Arc::clone(&watch), key.clone());
        // A send with no listener (a stopped job) is dropped, by design.
        let work = move || drop(tx.send(incoming_shape_of_copy(staged, &setup, active, seen).ok()));
        match std::thread::Builder::new().name("incoming-stock".into()).spawn(work) {
            Ok(_) => {
                self.0 = Some(Running { key: key.clone(), rx, watch });
                Answer::Running
            }
            Err(why) => {
                diag_warn!("the stock of {} is measured in the window: no worker could start: {why}", key.0);
                Answer::InWindow
            }
        }
    }
}
