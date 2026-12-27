//! The machine prompt (#5489; D31, flow v2 4.2a): a modal over the shell while
//! a new machine waits on `state.mode_prompt`. It asks before the document's or
//! active setup's machine is replaced and names the operations and the post
//! that the new machine does not take. Change and Cancel answer through the
//! command queue (`CommandKind::ResolveMachineMode`); Escape or the close
//! button is Cancel. Enter answers nothing: a decision prompt has no
//! default answer (#6176). Drawn by the kit `Confirm` (`kit_prompt`, #6002).
//!
//! Provenance: our own layout over the kit's `Confirm`, after the unsaved
//! prompt (#107). No HSMWorks material.

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use crate::state::{CommandKind, State};

#[path = "op_elsewhere_prompt.rs"]
mod op_elsewhere_prompt;
#[path = "delete_prompt.rs"]
mod delete_prompt;
#[path = "new_setup_prompt.rs"]
pub(crate) mod new_setup_prompt;

pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    mode_window(ctx, state);
    op_elsewhere_prompt::window(ctx, state);
    new_setup_prompt::window(ctx, state);
    delete_prompt::window(ctx, state);
}

fn mode_window(ctx: &egui::Context, state: &mut State) {
    let Some(held) = state.mode_prompt.as_ref() else {
        return;
    };
    let question = held.question();
    let findings = held.findings();
    let labels = super::kit_prompt::Labels { ok: "Change", left: None, cancel: "Cancel" };
    let header = if findings.is_empty() {
        ("help", "Change the machine", Tone::Info)
    } else {
        ("status_warning", "Change the machine", Tone::Warning)
    };
    let answer = super::kit_prompt::ask(
        ctx,
        Id::unique("machine-mode-prompt"),
        header,
        &labels,
        super::kit_prompt::takes_keys(state, super::kit_prompt::Prompt::MachineMode),
        |ui| {
            super::kit_prompt::message(ui, question);
            for line in &findings {
                super::kit_prompt::message(ui, line);
            }
            if !findings.is_empty() {
                super::kit_prompt::message(ui, "Nothing is deleted. An operation that does not fit stays in its place, is refused and holds the post, until you move it to another setup or suppress it. Undo restores the old machine.");
            }
        },
    );
    if let Some(action) = answer {
        state.pending.push_back(CommandKind::ResolveMachineMode(action == Action::Ok));
    }
}
