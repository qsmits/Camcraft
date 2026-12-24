//! Display caches for Checks, Issues and the Post hold. The post gate itself
//! judges the live document. History and the app's input observers invalidate
//! a reading on edits, including writes that do not advance the UI counter.
//! File inputs are checked independently, since a mounted file can change
//! outside the application. Provenance: CamCraft #2238, #5504 and #7054.

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::SystemTime;

use camcraft_app::{model, operation, program_print, setup};

use super::checks::{self, CheckRow};
use crate::state::State;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Revision {
    history: u64,
    docs: u64,
    world: u64,
    geometry: u64,
    names: u64,
    planner: bool,
}

impl Revision {
    fn of(state: &State) -> Self {
        Self {
            history: state.history.revision().get(),
            docs: state.doc_version,
            world: operation::display_revision(&state.world),
            geometry: model::geometry_revision(),
            names: model::model_revision(),
            planner: operation::planner_choice::planner_choice(&state.world),
        }
    }
}

/// The mounted files for a revision. Enumerate setups only when their inputs
/// change. Machine metadata and mounted post contents enter the key.
#[derive(Default)]
struct FileInputs(RefCell<Option<(Revision, Vec<PathBuf>)>>);

type FileMeta = (PathBuf, Option<(u64, Option<SystemTime>)>);

impl FileInputs {
    fn read(&self, state: &State, revision: Revision) -> Vec<FileMeta> {
        let mut slot = self.0.borrow_mut();
        if slot.as_ref().is_none_or(|(was, _)| *was != revision) {
            let mut names = setup::names(&state.world);
            if names.is_empty() { names.push(String::new()); }
            *slot = Some((revision, program_print::files(&state.world, &names)));
        }
        slot.as_ref().into_iter().flat_map(|(_, paths)| paths).map(|path| {
            let metadata = std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok()));
            (path.clone(), metadata)
        }).collect()
    }
}

/// A reading is valid only for the same document, world inputs and files.
/// Session files cannot change under an existing name; a new name can make
/// a previously missing mount readable, so the session lists count too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    revision: Revision,
    files: Vec<FileMeta>,
    pub(crate) scripts: camcraft_app::posting::job::MountedScripts,
    session_posts: Vec<String>,
    session_machines: Vec<String>,
}

impl Key {
    pub(crate) fn of(state: &State) -> Self {
        let _span = crate::frame_cost::span("checks/key");
        let revision = Revision::of(state);
        Self {
            revision,
            files: state.checks_cache.files.read(state, revision),
            scripts: camcraft_app::posting::job::MountedScripts::display(&state.world),
            session_posts: camcraft_app::session_files::post_names(),
            session_machines: camcraft_app::session_files::machine_names(),
        }
    }
}

/// The cached rows and the inputs they were computed from.
#[derive(Default)]
pub(crate) struct ChecksCache {
    key: Option<Key>,
    rows: Vec<CheckRow>,
    files: FileInputs,
    pub(crate) declarations: camcraft_app::fixture_view::VersionCache<std::sync::Arc<String>, crate::egui_app::post_script_options::Declarations>,
    pub(crate) page_details: crate::egui_app::op_page::PageDetails,
    pub(crate) operations: crate::operation_state::DerivedStates,
    pub(crate) document_rows: super::document_rows::DocumentRows,
    pub(crate) readiness: crate::egui_app::post_dialog_tabs::readiness::ReadinessCache,
    /// The Stale rows' warning lines (#6185): the same owner, no new field
    /// on `State`.
    pub(crate) stale_lines: super::stale_lines::StaleLines,
    /// The Stale rows' reasons (#6629): kept here so a dropped or new
    /// `State` shares none, cleared when the document closes.
    pub(crate) stale_reasons: super::stale_reason_cache::StaleReasons,
    /// The trunnion and rotary refusal rows (#6185): one slot, replaced when
    /// the edit revision moves.
    pub(crate) setup_refusals: super::setup_refusals::SetupRefusals,
    /// #6300: the stock-carry refusals of the setups, built once per input.
    pub(crate) stock: super::stock_reasons::StockReasons,
    /// D17: the tool numbers that a machine change changed: one slot.
    pub(crate) numbers: super::number_reasons::NumberReasons,
    /// Flow slice 50: the start holes of the wire setups, one slot.
    pub(crate) start_holes: crate::egui_app::setup_home::start_hole_row::StartHoleFacts,
    /// #8305: the fixtures that do not stand at the machined stock, once per change.
    pub(crate) seats: super::seat_rows::SeatRows,
    /// The Classic Cut 2S separation gap (#6384): one slot, replaced when its inputs change.
    pub(crate) separation: super::separation_reason::SeparationReason,
    /// The Threading insert-wider-than-pitch rows (#6383): one entry for each
    /// Threading operation, rebuilt only when that operation's own inputs
    /// (tool width and kind, pitch, tolerance) change; not keyed on the
    /// edit revision.
    pub(crate) thread_fit: super::thread_fit_rows::ThreadFitRows,
    /// #6238: the one stock-sim reading of the Checks collision row and the
    /// Issues card's sim rows, under the same key as the rows.
    pub(crate) sim: super::sim_rows::SimRows,
    /// #6372: the Fixture row's verdict as of the last computation, one
    /// `Copy` word, so the playback readout reads it without the rows.
    fixture: Option<checks::Verdict>,
    /// #6372: the bodies the Fixture row covered, from the same computation.
    pub(crate) cover: std::sync::Arc<super::fixture_cover::Coverage>,
    /// How many times the rows were computed (the counter test reads it).
    #[cfg_attr(not(test), allow(dead_code))]
    computed: usize,
    /// The causes of the refused and reviewed operations, once per change.
    pub(crate) causes: super::causes::Causes,
    /// #6123: each operation's post hold, once per change (`OperationState::read`).
    pub(crate) holds: crate::operation_state::PostHoldCache,
}

impl ChecksCache {
    /// Only a result for the current inputs belongs on the operation.
    pub(super) fn current_fixture(&self, key: &Key) -> Option<checks::Verdict> {
        self.fixture.filter(|_| self.key.as_ref() == Some(key))
    }

    /// A complete fixture walk of these inputs may clear Check again without
    /// machining a new path. A partial or refused check never clears it.
    pub(crate) fn fixture_confirmed(&self, key: &Key) -> bool {
        self.current_fixture(key) == Some(checks::Verdict::Passed)
    }

    /// How many times the rows were computed.
    #[cfg(test)]
    pub(crate) fn computed(&self) -> usize {
        self.computed
    }
}

impl State {
    pub(crate) fn fixture_not_run(&self) -> Option<String> {
        let cache = &self.checks_cache;
        if cache.current_fixture(&Key::of(self)) != Some(checks::Verdict::DidNotRun) {
            return None;
        }
        let row = cache.rows.iter().find(|r| r.check == checks::Check::Fixture)?;
        Some(format!("Fixture check did not run. {}", row.cause))
    }

    /// The Checks rows: from the cache while their inputs are unchanged.
    pub(crate) fn check_rows(&mut self) -> Vec<CheckRow> {
        let key = Key::of(self);
        if self.checks_cache.key.as_ref() != Some(&key) {
            let _span = crate::frame_cost::span("issues_checks");
            let (rows, cover) = key.scripts.with_snapshot(|| checks::collect_covered(self));
            self.checks_cache.rows = rows;
            self.checks_cache.cover = std::sync::Arc::new(cover);
            self.checks_cache.fixture =
                self.checks_cache.rows.iter().find(|r| r.check == checks::Check::Fixture).map(|r| r.verdict);
            self.checks_cache.key = Some(key);
            self.checks_cache.computed += 1;
        }
        self.checks_cache.rows.clone()
    }

    /// A playback reader also verifies the input key before showing the mark.
    pub(crate) fn fixture_verdict(&mut self) -> Option<checks::Verdict> {
        if self.checks_cache.key.as_ref() != Some(&Key::of(self)) {
            let _ = self.check_rows();
        }
        self.checks_cache.fixture
    }

    /// The Fixture verdict with the bodies it covered (#6372), for the readout.
    pub(crate) fn fixture_read(&mut self) -> Option<(checks::Verdict, super::fixture_cover::Cover)> {
        let verdict = self.fixture_verdict()?;
        Some((verdict, self.checks_cache.cover.cover()))
    }
}
