//! The one question of "New setup…" (flow v2 4.1): on the same machine or on
//! another one. The new setup is the next clamping: its page then shows what
//! nobody confirmed yet. Cancel, Escape and the close button change nothing.
//! Provenance: our own layout over the kit's `Confirm` (`kit_prompt`).

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use camcraft_app::machine::Kind;
use camcraft_app::{setup, setup_mount};

use super::super::kit_prompt::{self, Labels, Prompt};
use crate::op_elsewhere::NewSetup;
use crate::state::State;

/// The id of the prompt.
const ID: &str = "new-setup-prompt";
pub(crate) const SAME: &str = "On the same machine";
pub(crate) const OTHER: &str = "On another machine\u{2026}";

pub(super) fn window(ctx: &egui::Context, state: &mut State) {
    if !state.machines_pane.ask_new_setup {
        return;
    }
    let w = &state.world;
    let last = setup::names(w).pop();
    let from = last.as_deref().unwrap_or("the setup");
    let mount = setup_mount::machine_of(w, last.as_deref());
    let on = format!("{} is on {}.", last.as_deref().unwrap_or("The setup"), setup_mount::machine_label(&mount));
    // The stock is carried on one mill only; elsewhere the setup gets a copy.
    let stock = if setup_mount::kind_of_setup(w, last.as_deref()) == Kind::Mill {
        format!("On the same machine it starts with the stock as {from} leaves it, and with the next free work offset. On another machine it starts with a copy of the raw block: the cuts of {from} are not in it.")
    } else {
        format!("It starts with a copy of the raw block of {from}, whose cuts are not in it, and with the next free work offset of its machine.")
    };
    let labels = Labels { ok: SAME, left: Some(OTHER), cancel: "Cancel" };
    let keys = kit_prompt::takes_keys(state, Prompt::OpElsewhere);
    let answer = kit_prompt::ask(ctx, Id::unique(ID), ("help", "New setup", Tone::Info), &labels, keys, |ui| {
        kit_prompt::message(ui, on);
        kit_prompt::message(ui, stock);
        kit_prompt::message(ui, "Then turn the part, and set its work zero and its workholding.");
    });
    let Some(action) = answer else { return };
    state.machines_pane.ask_new_setup = false;
    match action {
        Action::Ok => NewSetup::SameMachine.queue(state),
        Action::Apply => state.choose_machine_for_new_setup(None),
        _ => {}
    }
}
