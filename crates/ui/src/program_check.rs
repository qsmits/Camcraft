//! Whether a posted program is still what a post would write now (flow slice
//! 46). The document moved, and the quick test of the inputs (`program_print`)
//! sees no difference: then the post's own check runs on a copy of the document,
//! off the window's thread, once the document stands still, and the text of each
//! file is compared with the posted one. Until it answers the program is "Not
//! checked", never "Posted": an old program at the machine is the mistake that
//! this must not make. Nothing is written.
//! Provenance: our own code, the pattern of `post_job::hold`.

use std::hash::{DefaultHasher, Hasher};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::JoinHandle;
use std::time::Duration;

use camcraft_app::clock::Instant;
use camcraft_app::document_copy::Staged;
use camcraft_app::posting::job::{self, Checked, Inputs, PostRequest, Watch};

use crate::post_job::Stamp;
use crate::state::State;

/// How long the document stands still before the check starts.
const STILL: Duration = Duration::from_millis(1500);

/// The files that a post would write now: the setups and the text of each.
type Texts = Vec<(Vec<String>, u64)>;

struct Running {
    stamp: Stamp,
    rx: Receiver<Checked>,
    worker: JoinHandle<()>,
    watch: Arc<Watch>,
    since: Instant,
}

#[derive(Default)]
pub(crate) struct ProgramCheck {
    waiting: Option<(Stamp, Instant)>,
    running: Option<Running>,
    /// A dropped check: it ends at its next stop point.
    stopping: Option<JoinHandle<()>>,
    /// The last answer and the document that it is about; no files when the
    /// post refuses or the document cannot be copied.
    answer: Option<(Stamp, Texts)>,
    /// The machine files and post scripts on disk.
    pub(crate) disk: crate::program_files::Disk,
}

/// The number of a program text.
#[must_use]
pub(crate) fn text_print(program: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    h.write(program);
    h.finish()
}

impl ProgramCheck {
    /// Whether the file of `setups` is still the text `print`, for the document
    /// `now`; `None` while nobody knows.
    pub(crate) fn same(&self, now: &Stamp, setups: &[String], print: u64) -> Option<bool> {
        let (at, texts) = self.answer.as_ref()?;
        (at == now).then(|| texts.iter().any(|(s, text)| s == setups && *text == print))
    }

    /// A check waits or runs: the window keeps drawing until it answers.
    pub(crate) fn busy(&self) -> bool {
        self.waiting.is_some() || self.running.is_some()
    }

    fn drop_run(&mut self) {
        if let Some(run) = self.running.take() {
            run.watch.stop();
            self.stopping = Some(run.worker);
        }
    }
}

impl State {
    /// Start the check when it is needed, and take its answer. Returns whether
    /// a word can have changed.
    pub(crate) fn advance_program_check(&mut self) -> bool {
        let now = self.post_stamp();
        let landed = crate::program_files::check(self, Instant::now()) | self.land_program_check(&now);
        let known = self.post_jobs.programs.answer.as_ref().is_some_and(|(at, _)| *at == now);
        if known || !self.post_jobs.background || !self.programs_to_check() {
            let check = &mut self.post_jobs.programs;
            check.waiting = None;
            check.drop_run();
            return landed;
        }
        let busy = self.post_jobs.needs_poll() || self.post_jobs.hold.busy();
        let check = &mut self.post_jobs.programs;
        if check.running.as_ref().is_some_and(|run| run.stamp != now) {
            check.drop_run();
        }
        if check.running.is_some() {
            return landed;
        }
        let since = match &check.waiting {
            Some((at, since)) if *at == now => *since,
            _ => {
                check.waiting = Some((now, Instant::now()));
                return landed;
            }
        };
        if check.stopping.as_ref().is_some_and(JoinHandle::is_finished) {
            check.stopping = None;
        }
        // A press of Post and the Post window go first.
        if since.elapsed() >= STILL && !busy && check.stopping.is_none() {
            self.start_program_check(now);
        }
        landed
    }

    fn land_program_check(&mut self, now: &Stamp) -> bool {
        let Some(run) = &self.post_jobs.programs.running else { return false };
        let checked = match run.rx.try_recv() {
            Ok(checked) => Some(checked),
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => None,
        };
        let Some(run) = self.post_jobs.programs.running.take() else { return false };
        if run.stamp != *now {
            return false;
        }
        let texts: Texts = match checked {
            Some(Checked::Passed(post)) => post.texts().into_iter().map(|(setups, text)| (setups.to_vec(), text_print(text.as_bytes()))).collect(),
            // A program that the post refuses now is not the posted one, and a
            // document that cannot be copied is not proven to be it.
            Some(Checked::Refused(_) | Checked::NotCopied(_)) | None => Vec::new(),
        };
        diag_info!("the posted programs were compared in {:.1} s: {} file(s)", run.since.elapsed().as_secs_f64(), texts.len());
        self.post_jobs.programs.answer = Some((run.stamp, texts));
        true
    }

    fn start_program_check(&mut self, stamp: Stamp) {
        self.post_jobs.programs.waiting = None;
        let Some(path) = self.post_view.as_ref().map(|v| v.path.clone()) else { return };
        let request = PostRequest::Program(path);
        let staged = match (job::in_window(&self.world, &request), Staged::of(&self.world)) {
            (None, Ok(staged)) => staged,
            // The job cannot take it: not proven, so not "Posted".
            _ => {
                self.post_jobs.programs.answer = Some((stamp, Vec::new()));
                return;
            }
        };
        let inputs = Inputs::capture(&self.world, &request);
        let (tx, rx) = mpsc::channel();
        let watch = Arc::new(Watch::default());
        let seen = Arc::clone(&watch);
        // A send with no listener (a dropped check) is dropped, by design.
        let work = move || drop(tx.send(job::check_with_inputs(staged, request, None, inputs, seen)));
        match std::thread::Builder::new().name("program-check".into()).spawn(work) {
            Ok(worker) => self.post_jobs.programs.running = Some(Running { stamp, rx, worker, watch, since: Instant::now() }),
            Err(why) => {
                diag_warn!("the posted programs are not compared: no worker could start: {why}");
                self.post_jobs.programs.answer = Some((stamp, Vec::new()));
            }
        }
    }
}
