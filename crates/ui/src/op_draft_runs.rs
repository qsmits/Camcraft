//! Simulate and Deviate after the edits of the page (flow v2 10.1: the window
//! or the mode never shows a state that is older than the page). The edits
//! are applied, the page's operation generates, and the mode starts when its
//! new path has landed; the same for a page whose operation is out of date
//! (applied, not generated since). A generation that gives no current path says so, and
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
    /// for the new path of the page's operation.
    pub(crate) fn page_before_mode(&mut self, mode: Mode) -> bool {
        let name = self.op_ui.name.clone();
        let edits = self.has_page_edits();
        if !self.apply_open_page(mode.not_started()) {
            return false;
        }
        // Applied earlier and not generated since: the path on screen is
        // older than the page (the read's probe n1).
        let stale = model::find_by_name(&self.world, &name).is_some_and(|e| status_of(&self.world, &e) == OpStatus::Stale);
        if !edits && !stale {
            return true;
        }
        self.pending.push_back(CommandKind::GenerateOperation(name.clone()));
        let what = if edits { "the edits are applied" } else { "its path is out of date" };
        *self.status = format!("{}: {what}; {} starts when its new path is generated", self.op_label(&name), mode.name());
        self.op_page.then = Some((name, mode));
        false
    }

    /// The mode that waits starts once the path of its operation has landed.
    pub(crate) fn start_waiting_mode(&mut self) {
        let Some((name, _)) = &self.op_page.then else { return };
        let queued = self.pending.iter().any(|c| matches!(c, CommandKind::EditOperationPage { name: n, .. } | CommandKind::GenerateOperation(n) if n == name));
        if queued || self.generation_queued(name) || self.generation_progress_of(name).is_some() {
            return;
        }
        let Some((name, mode)) = self.op_page.then.take() else { return };
        let current = model::find_by_name(&self.world, &name).is_some_and(|e| status_of(&self.world, &e) == OpStatus::Ok);
        if !current {
            *self.status = format!("{}: {} - its path is not up to date", self.op_label(&name), mode.not_started());
            return;
        }
        match mode {
            Mode::Simulate if self.sim.is_none() => self.sim = Some(Sim::new()),
            Mode::Deviate if self.program_sim.is_none() => crate::actions::toggle_deviate(self),
            _ => {}
        }
    }
}
