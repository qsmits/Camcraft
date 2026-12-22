//! The Machines window as the answer "on another machine" of a new setup
//! (flow v2 4.1, 4.2a): its Library page alone, with the machines that can run
//! the operation that waits. The primary button makes the setup on the
//! selected machine; Close and Escape change nothing.
//! Provenance: our own page over the SolidCraft kit's public controls.

use std::sync::Arc;

use camcraft_app::machine::library::{MachineEntry, MachineSource};
use camcraft_app::operation::KindInfo;

use super::rows::{ALL, GROUPS, View};
use super::{Page, TITLE, library};
use crate::op_elsewhere::NewSetup;
use crate::state::{CommandKind, State};

/// The label of the primary button.
pub(crate) const CREATE: &str = "Create setup";

/// What the window chooses a machine for. View state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NewSetupPick {
    /// The kind of the first operation of the new setup.
    pub first: Option<usize>,
}

impl State {
    /// Open the window to choose the machine of a new setup, which gets the
    /// operation kind `first`.
    pub(crate) fn choose_machine_for_new_setup(&mut self, first: Option<usize>) {
        let p = &mut self.machines_pane;
        p.pick = Some(NewSetupPick { first });
        p.page = Page::Library;
        p.window = Some(String::new());
        p.selected = None;
        library::show(self);
        // A machine that fits must be in sight: with no starred one, show all.
        if super::rows::view(self).groups.is_empty() {
            self.machines_pane.browse.source = ALL;
        }
        if self.machines_pane.pick.as_ref().is_some_and(|p| p.first.is_some()) {
            // Few machines are left: their groups stand open.
            let slots: Vec<usize> = super::rows::view(self).groups.iter().map(|g| g.slot).collect();
            for slot in slots {
                self.machines_pane.browse.set_open(slot, true);
            }
        }
    }
}

/// The window's title.
pub(super) fn title(pick: NewSetupPick) -> String {
    match pick.first.and_then(|i| KindInfo::ALL.get(i)) {
        Some(kind) => format!("{TITLE} - new setup for {}", kind.label),
        None => format!("{TITLE} - new setup"),
    }
}

/// The hover words of the primary button.
pub(super) fn hint(pick: NewSetupPick) -> String {
    match pick.first.and_then(|i| KindInfo::ALL.get(i)) {
        Some(kind) => format!("Make a new setup on this machine, with {} in it", kind.label),
        None => "Make a new setup on this machine".to_owned(),
    }
}

/// The view with the machines that can run the operation that waits.
pub(super) fn only_fitting(view: View, first: usize, list: &[MachineEntry]) -> View {
    let Some(kind) = KindInfo::ALL.get(first) else { return view };
    let mut view = view;
    view.groups.retain(|g| GROUPS.get(g.slot).and_then(|(k, _)| *k).is_some_and(|k| kind.admits(k)));
    let shown: usize = view.groups.iter().map(|g| g.rows.len()).sum();
    view.count = format!("{shown} of {} machines - only {} runs {}", list.len(), crate::op_elsewhere::machine_words(kind), kind.label);
    if !view.groups.iter().any(|g| g.slot == view.first) {
        view.first = view.groups.first().map_or(view.first, |g| g.slot);
    }
    view
}

/// The machine is chosen: for the new setup, or for the active one.
pub(super) fn use_machine(state: &mut State, source: MachineSource) {
    match state.machines_pane.pick.take() {
        Some(pick) => {
            state.machines_pane.window = None;
            NewSetup::On(Box::new(source), pick.first).queue(state);
        }
        None => state.pending.push_back(CommandKind::UseCatalogueMachine(source)),
    }
}

/// The view that the page draws now, filtered for a pick.
pub(super) fn filtered(view: View, pick: Option<NewSetupPick>, list: &[MachineEntry]) -> Arc<View> {
    Arc::new(match pick.and_then(|p| p.first) {
        Some(first) => only_fitting(view, first, list),
        None => view,
    })
}
