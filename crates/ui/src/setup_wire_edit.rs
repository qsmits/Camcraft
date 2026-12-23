//! The wire Setup home's document edits (flow slice 51c, #3183), queued as
//! `CommandKind::SetupWire` and run by the one command door: a setup's
//! start holes (`SetStartHoles`, from the Pick of the Start holes row) and
//! the wire of every Wire Contour of a setup (`RetoolSetupWire`, after the
//! confirm). Each is one undo step; a refusal is the command's own words,
//! in the setup's error line.
//!
//! Provenance: our own routing over this repo's commands; no vendor material.

use camcraft_app::commands::setup_start_holes::SetStartHoles;
use camcraft_app::commands::setup_wire::RetoolSetupWire;
use camcraft_app::setup_start_holes::StartHole;

use crate::state::{ErrorScope, State};

/// One edit of the wire Setup home.
#[derive(Debug)]
pub enum SetupWireEdit {
    /// The setup's start holes as they stand after one pick, and the
    /// sentence the status line says once they are stored. `diameter`: what
    /// the new hole is judged with (`start_hole_room`).
    StartHoles { setup: String, holes: Vec<StartHole>, diameter: f64, said: String },
    /// Put `wire` on every Wire Contour of `setup` (`None`: the unnamed one).
    Wire { setup: Option<String>, wire: String },
}

/// Run one edit as its command, or say why not.
pub(crate) fn apply(state: &mut State, edit: SetupWireEdit) {
    match edit {
        SetupWireEdit::StartHoles { setup, holes, diameter, said } => match SetStartHoles::sized(&state.world, &setup, holes, diameter) {
            Ok(command) => {
                state.execute_edit(command);
                *state.status = said;
            }
            Err(err) => state.refuse(ErrorScope::Setup, format!("start holes not stored: {err}")),
        },
        SetupWireEdit::Wire { setup, wire } => match RetoolSetupWire::new(&state.world, setup.as_deref(), &wire) {
            Ok(command) => {
                let n = command.changes().len();
                state.execute_edit(command);
                let contours = if n == 1 { "1 Wire Contour".to_owned() } else { format!("{n} Wire Contours") };
                *state.status = format!("{wire} on {contours} - one undo step");
            }
            Err(err) => state.refuse(ErrorScope::Setup, format!("wire not changed: {err}")),
        },
    }
}
