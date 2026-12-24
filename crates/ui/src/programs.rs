//! The programs that this document posted (flow slice 46, flow v2 4.4): one for
//! each posted file, each with its own state. The one that the Program page and
//! the G-code window show is `State::post_view`; its record holds the others,
//! so a New or an Open that drops the viewer drops them all. View state: no
//! command, nothing in the file.
//! Provenance: our own design notes (flow v2 4.4).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use camcraft_app::post::TraceBlock;
use camcraft_app::posting::Posted;
use camcraft_app::{program_print, setup};

use crate::state::{PostView, State, UiTarget};

/// What is remembered of one answer: the document it was read at, and whether
/// the quick test saw a difference there.
type Seen = Arc<Mutex<Option<(crate::post_job::Stamp, bool)>>>;

/// What a program row says of its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Word {
    /// The file is what a post would write now.
    Posted,
    /// It is not, or a post would be refused now.
    OutOfDate,
    /// The document moved, and nobody compared the file yet.
    NotChecked,
}

/// When a post landed and what it was made of (flow v2 4.4, in memory only).
#[derive(Clone, Debug)]
pub struct PostRecord {
    /// When the post landed (the wasm-safe clock seam; the UI crate has
    /// no local time zone, so the band says how long ago).
    pub(crate) at: camcraft_app::clock::Instant,
    /// `State::post_stamp` when the post landed.
    stamp: crate::post_job::Stamp,
    /// The setups in the file, in program order (`""`: the implicit one).
    pub(crate) setups: Vec<String>,
    /// What the program was made of (`program_print`), and its text.
    print: u64,
    text: u64,
    /// What the post script warned of in this file. The file does not change
    /// with the document, so the G-code window keeps it.
    pub(crate) warnings: Vec<String>,
    /// The machine file and the post script that it was made with.
    pub(crate) files: crate::program_files::Files,
    seen: Seen,
    /// The other programs of the document, on the shown one only.
    others: Vec<PostView>,
}

impl PostRecord {
    /// The state of the program. An input of its own setups that moved makes it
    /// out of date at once (the quick test, read again only when the document
    /// moved). Without one it is "Posted" only when the text of a post of this
    /// very document was compared with it (`program_check`). A machine file or
    /// a post script that changed on disk moves no document: it counts first.
    pub(crate) fn word(&self, state: &State) -> Word {
        let now = state.post_stamp();
        if state.post_jobs.programs.disk.changed(&self.files) {
            return Word::OutOfDate;
        }
        if now == self.stamp {
            return Word::Posted;
        }
        if self.moved(state, now) {
            return Word::OutOfDate;
        }
        match state.post_jobs.programs.same(&now, &self.setups, self.text) {
            Some(true) => Word::Posted,
            Some(false) => Word::OutOfDate,
            None => Word::NotChecked,
        }
    }

    fn moved(&self, state: &State, now: crate::post_job::Stamp) -> bool {
        let read = || program_print::of(&state.world, &self.setups) != self.print;
        let Ok(mut seen) = self.seen.lock() else { return read() };
        match seen.as_ref() {
            Some((at, is)) if *at == now => *is,
            _ => {
                let is = read();
                *seen = Some((now, is));
                is
            }
        }
    }

    /// For tests: as if another text was posted.
    #[cfg(test)]
    pub(crate) fn forge_text(&mut self) {
        self.text = self.text.wrapping_add(1);
    }

    /// How long ago the post landed: "just now", "12 min ago", "2 h 5 min ago".
    pub(crate) fn ago(&self) -> String {
        let min = self.at.elapsed().as_secs() / 60;
        match min {
            0 => "just now".to_owned(),
            1..60 => format!("{min} min ago"),
            _ => format!("{} h {} min ago", min / 60, min % 60),
        }
    }
}

/// One file that a post wrote.
pub(crate) struct Written {
    path: PathBuf,
    program: String,
    line_pos: Vec<Option<[f64; 3]>>,
    blocks: Vec<TraceBlock>,
    not_judged: Option<String>,
    warnings: Vec<String>,
    setups: Vec<String>,
}

impl Written {
    pub(crate) fn new(path: PathBuf, posted: Posted, setups: Vec<String>) -> Self {
        let Posted { program, line_pos, blocks, not_judged, warnings, .. } = posted;
        Self { path, program, line_pos, blocks, not_judged, warnings, setups }
    }
}

impl State {
    /// The setups of the document as a program names them.
    pub(crate) fn program_setups(&self) -> Vec<String> {
        let names = setup::names(&self.world);
        if names.is_empty() { vec![String::new()] } else { names }
    }

    /// Take the files of a post: each is a program, the first is shown and its
    /// row is selected. With `all` they are the whole document; else the
    /// programs of other setups stay.
    pub(crate) fn take_programs(&mut self, files: Vec<Written>, all: bool) {
        let mut views: Vec<PostView> = files.into_iter().map(|f| self.program_view(f)).collect();
        if !all {
            let fresh: Vec<Vec<String>> = views.iter().filter_map(|v| v.record.as_ref().map(|r| r.setups.clone())).collect();
            let old = self.post_view.take().map(split).unwrap_or_default();
            views.extend(old.into_iter().filter(|v| v.record.as_ref().is_some_and(|r| !fresh.contains(&r.setups))));
        }
        if !views.is_empty() {
            self.post_view = join(views, 0);
            self.bind_post_warning();
            self.post_jobs.programs.disk.look_now();
            crate::program_files::check(self, camcraft_app::clock::Instant::now());
            self.ui_target = UiTarget::Program;
        }
    }

    fn program_view(&self, f: Written) -> PostView {
        let print = program_print::of(&self.world, &f.setups);
        let files = crate::program_files::read(program_print::files(&self.world, &f.setups));
        let text = crate::program_check::text_print(f.program.as_bytes());
        let record = PostRecord { at: camcraft_app::clock::Instant::now(), stamp: self.post_stamp(), setups: f.setups, print, text, warnings: f.warnings.iter().map(|w| crate::egui_app::post_refusal::words::shop_text(w)).collect(), files, seen: Seen::default(), others: Vec::new() };
        PostView {
            path: f.path,
            program: f.program,
            line_pos: f.line_pos,
            open: crate::post_file::OPEN_WINDOW_AFTER_POST,
            line: 0,
            blocks: f.blocks,
            trace: false,
            not_judged: f.not_judged,
            record: Some(record),
        }
    }

    /// What was read at the stamp `was` holds at `now` too (`program_setup`).
    pub(crate) fn restamp_programs(&mut self, was: crate::post_job::Stamp, now: crate::post_job::Stamp) {
        let Some(shown) = self.post_view.as_mut().and_then(|v| v.record.as_mut()) else { return };
        let mut again = |r: &mut PostRecord| if r.stamp == was { r.stamp = now };
        shown.others.iter_mut().filter_map(|v| v.record.as_mut()).for_each(&mut again);
        again(shown);
    }

    /// Every posted program, in the order of the setups.
    #[must_use]
    pub(crate) fn programs(&self) -> Vec<&PostView> {
        let Some(shown) = self.post_view.as_ref() else { return Vec::new() };
        let others = shown.record.as_ref().map(|r| r.others.as_slice()).unwrap_or_default();
        let mut all: Vec<&PostView> = std::iter::once(shown).chain(others).filter(|v| v.record.is_some()).collect();
        let order = setup::names(&self.world);
        all.sort_by_key(|v| {
            let first = v.record.as_ref().and_then(|r| r.setups.first());
            first.and_then(|s| order.iter().position(|n| n == s)).unwrap_or(usize::MAX)
        });
        all
    }

    /// A program waits for the comparison of its text.
    pub(crate) fn programs_to_check(&self) -> bool {
        self.programs().iter().filter_map(|v| v.record.as_ref()).any(|r| r.word(self) == Word::NotChecked)
    }

    /// Show the program of the file `path` in the page and in the G-code window.
    pub(crate) fn show_program(&mut self, path: &Path) {
        let Some(shown) = self.post_view.take() else { return };
        let open = shown.open;
        let mut views = split(shown);
        let at = views.iter().position(|v| v.path == path).unwrap_or(0);
        for v in &mut views {
            v.open = false;
        }
        if let Some(v) = views.get_mut(at) {
            v.open = open;
        }
        self.post_view = join(views, at);
    }
}

/// The shown program and the others, as one list.
fn split(mut shown: PostView) -> Vec<PostView> {
    let others = shown.record.as_mut().map(|r| std::mem::take(&mut r.others)).unwrap_or_default();
    std::iter::once(shown).chain(others).collect()
}

/// The list with the program `at` shown and the others in its record.
fn join(mut views: Vec<PostView>, at: usize) -> Option<PostView> {
    if at >= views.len() {
        return None;
    }
    let mut shown = views.remove(at);
    if let Some(r) = shown.record.as_mut() {
        r.others = views;
    }
    Some(shown)
}

#[cfg(test)]
#[path = "programs_tests.rs"]
mod tests;
