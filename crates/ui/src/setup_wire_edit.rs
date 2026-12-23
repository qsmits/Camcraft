//! The wire Setup home's document edits (flow slice 51c, #3183), queued as
//! `CommandKind::SetupWire` and run by the one command door: a setup's
//! start holes (`SetStartHoles`, from the Pick of the Start holes row).
//! Each is one undo step; a refusal is the command's own words, in the
//! setup's error line.
//!
//! Provenance: our own routing over this repo's commands; no vendor material.

use camcraft_app::commands::setup_start_holes::SetStartHoles;
use camcraft_app::setup_start_holes::StartHole;

use crate::state::{ErrorScope, State};

/// One edit of the wire Setup home.
#[derive(Debug)]
pub enum SetupWireEdit {
    /// The setup's start holes as they stand after one pick, and the
    /// sentence the status line says once they are stored.
    StartHoles { setup: String, holes: Vec<StartHole>, said: String },
}

/// Run one edit as its command, or say why not.
pub(crate) fn apply(state: &mut State, edit: SetupWireEdit) {
    match edit {
        SetupWireEdit::StartHoles { setup, holes, said } => match SetStartHoles::new(&state.world, &setup, holes) {
            Ok(command) => {
                state.execute_edit(command);
                *state.status = said;
            }
            Err(err) => state.refuse(ErrorScope::Setup, format!("start holes not stored: {err}")),
        },
    }
}
