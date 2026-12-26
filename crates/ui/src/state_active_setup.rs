//! The active setup follows the selection (flow v2 4.2, slice 43): a click
//! on a setup, on one of its operations or on one of its program entries
//! makes that setup active. Activation is view state, as a selection is:
//! no undo step and no dirty flag. The status line names the setup, its
//! machine kind and its machine, and says so when the ribbon changes.
//! Provenance: CamCraft's own design notes (flow v2 4.2); no outside source.

use camcraft_app::commands::ActivateSetup;
use camcraft_app::{machine, machine_modes, model, program_entry, setup, setup_mount};

use crate::state::{ErrorScope, State};

impl State {
    /// Make `name` the active setup as view state (`None` clears the
    /// cursor to the first setup). An unknown name is refused in the Setup
    /// scope, as the command refused it.
    pub(crate) fn follow_setup(&mut self, name: Option<String>) {
        if name.is_some() && setup::active(&self.world) == name {
            return;
        }
        let before = machine::kind_of(&self.world);
        match ActivateSetup::new(&self.world, name.as_deref()) {
            Ok(follow) => {
                follow.follow(&self.world);
                self.drop_foreign_operation();
                // The view, the Heights key, the stock and the ribbon read
                // the active setup: draw them again.
                self.doc_version += 1;
                *self.status = active_line(&self.world, name.as_deref(), before);
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("setup not activated: {err}")),
        }
    }

    /// A selected operation of a setup that is not the active one any more is
    /// not selected any more: its heights, its stock and the commands on "the
    /// selected operation" would act on the setup that was left.
    pub(crate) fn drop_foreign_operation(&mut self) {
        let Some(name) = self.selected_operation() else { return };
        let of = model::find_by_name(&self.world, &name).and_then(|e| program_entry::effective_setup(&self.world, &e));
        if of != setup::active(&self.world) {
            self.select(None);
        }
    }
}

/// "Setup2 is active · Milling on Fehlmann Picomax 55", plus "· the ribbon
/// shows its operations" when the machine kind changed with it.
#[must_use]
pub(crate) fn active_line(world: &camcraft_app::world::World, name: Option<&str>, before: machine::Kind) -> String {
    let Some(name) = name else {
        return "active-setup cursor cleared".to_owned();
    };
    let kind = setup_mount::kind_of_setup(world, Some(name));
    let words = machine_modes::mode_row(kind).map_or("this machine kind", |(_, caption, _)| caption);
    let mount = setup_mount::machine_of(world, Some(name));
    let mut line = if mount.1.is_none() && mount.0.is_empty() {
        format!("{name} is active \u{b7} no machine yet")
    } else {
        format!("{name} is active \u{b7} {words} on {}", setup_mount::machine_label(&mount))
    };
    if kind != before {
        line.push_str(" \u{b7} the ribbon shows its operations");
    }
    line
}
