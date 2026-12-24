//! Simulate and Deviate after the edits of the page (flow v2 10.1: the window
//! or the mode never shows a state that is older than the page). The edits
//! are applied, the page's operation generates, and the mode starts when its
//! new path has landed; the same for each operation of the program whose path
//! is out of date (applied, not generated since). A generation that gives no current path says so, and
//! the mode does not start.
//! Provenance: our own page law; no vendor material.

use camcraft_app::model;
use camcraft_app::operation::{OpStatus, status_of};

use crate::state::{CommandKind, Sim, State};

/// A mode that reads the paths of the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The transport of the ribbon's Simulate.
    Simulate,
    /// The stock simulation of the program (Deviate).
    Deviate,
}

impl Mode {
    fn not_started(self) -> &'static str {
        match self {
            Mode::Simulate => "simulation not started",
            Mode::Deviate => "deviation not run",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Mode::Simulate => "the simulation",
            Mode::Deviate => "Deviate",
        }
    }
}

impl State {
    /// The edits of the page before `mode` starts. True: start it now. False:
    /// the document refused the edits (the page says why), or the mode waits
    /// for the new paths of the operations whose path is out of date.
    pub(crate) fn page_before_mode(&mut self, mode: Mode) -> bool {
        let name = self.op_ui.name.clone();
        let edits = self.has_page_edits();
        if !self.apply_open_page(mode.not_started()) {
            return false;
        }
        let mut names = if edits { vec![name] } else { Vec::new() };
        names.extend(self.old_paths().into_iter().filter(|n| !names.contains(n)).collect::<Vec<_>>());
        let Some(first) = names.first() else { return true };
        let what = if edits { "the edits are applied" } else { "its path is out of date" };
        let when = if names.len() == 1 { "its new path is generated".to_owned() } else { format!("{} new paths are generated", names.len()) };
        *self.status = format!("{}: {what}; {} starts when {when}", self.op_label(first), mode.name());
        self.pending.extend(names.iter().cloned().map(CommandKind::GenerateOperation));
        self.op_page.then = Some((names, mode));
        false
    }

    /// The operations of the program whose path on screen is of older numbers,
    /// in program order: each mode plays every path, not only the page's. An
    /// operation whose generation failed keeps an old path too.
    fn old_paths(&self) -> Vec<String> {
        let w = &self.world;
        camcraft_app::setup::operation_order(w)
            .into_iter()
            .filter(|(_, e)| !camcraft_app::active_program::is_suppressed(w, e) && model::toolpath_nonempty(w, e) && status_of(w, e) != OpStatus::Ok)
            .map(|(n, _)| n)
            .collect()
    }

    /// The mode that waits starts once the paths of its operations have landed.
    pub(crate) fn start_waiting_mode(&mut self) {
        let Some((names, _)) = &self.op_page.then else { return };
        let queued = |name: &String| self.pending.iter().any(|c| matches!(c, CommandKind::EditOperationPage { name: n, .. } | CommandKind::GenerateOperation(n) if n == name));
        if names.iter().any(|n| queued(n) || self.generation_queued(n) || self.generation_progress_of(n).is_some()) {
            return;
        }
        let Some((mut names, mode)) = self.op_page.then.take() else { return };
        // A new path can put an operation after it out of date (its rest cut).
        let old = self.old_paths();
        let more: Vec<String> = old.iter().filter(|n| !names.contains(n)).cloned().collect();
        let missing = names.iter().find(|n| model::find_by_name(&self.world, n).is_some_and(|e| status_of(&self.world, &e) != OpStatus::Ok));
        if let Some(name) = missing {
            *self.status = format!("{}: {} - its path is not up to date", self.op_label(name), mode.not_started());
            return;
        }
        if !more.is_empty() {
            self.pending.extend(more.iter().cloned().map(CommandKind::GenerateOperation));
            names.extend(more);
            self.op_page.then = Some((names, mode));
            return;
        }
        match mode {
            Mode::Simulate if self.sim.is_none() => self.sim = Some(Sim::new()),
            Mode::Deviate if self.program_sim.is_none() => crate::actions::toggle_deviate(self),
            _ => {}
        }
    }
}
