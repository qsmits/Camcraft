//! The question of an operation that the machine of the active setup cannot
//! run (flow v2 4.2a, D30): add it to a setup that can run it, or make a new
//! setup on another machine. Cancel, Escape and the close button change
//! nothing. Drawn by the kit `Confirm` (`kit_prompt`).
//! Provenance: our own layout over the kit's `Confirm`.

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use camcraft_app::{model, setup, setup_mount};

use super::super::kit_prompt::{self, Labels, Prompt};
use crate::op_elsewhere::{self, Cargo};
use crate::state::State;

/// The id of the prompt.
const ID: &str = "op-elsewhere-prompt";
/// The answer that opens the Machines window.
pub(crate) const NEW_SETUP: &str = "New setup on another machine\u{2026}";
/// The same answer beside a setup that fits: the kit cuts a long left button.
pub(crate) const NEW_SETUP_SHORT: &str = "New setup\u{2026}";

pub(super) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(held) = state.machines_pane.elsewhere.clone() else { return };
    let w = &state.world;
    // An operation that moves stands in its own setup, not in the active one.
    let own = match &held.cargo {
        Cargo::Move(op, _) => model::find_by_name(w, op).and_then(|e| model::operation_of(w, &e)).and_then(|op| op.setup),
        Cargo::New(_) => None,
    };
    let active = own.or_else(|| setup::active(w));
    let on = setup_mount::machine_label(&setup_mount::machine_of(w, active.as_deref()));
    let here = format!("{} is on {on}.", active.as_deref().unwrap_or("The setup"));
    let there = held.fits.as_deref().map(|n| format!("{n} can run it, on {}.", setup_mount::machine_label(&setup_mount::machine_of(w, Some(n)))));
    let add = held.fits_answer();
    let labels = match &add {
        Some(add) => Labels { ok: add, left: Some(NEW_SETUP_SHORT), cancel: "Cancel" },
        None => Labels { ok: NEW_SETUP, left: None, cancel: "Cancel" },
    };
    let title = held.title();
    let keys = kit_prompt::takes_keys(state, Prompt::OpElsewhere);
    let answer = kit_prompt::ask(ctx, Id::unique(ID), ("help", &title, Tone::Info), &labels, keys, |ui| {
        kit_prompt::message(ui, here);
        if let Some(there) = there {
            kit_prompt::message(ui, there);
        }
    });
    let Some(action) = answer else { return };
    state.machines_pane.elsewhere = None;
    match (action, held.fits) {
        (Action::Ok, Some(name)) => op_elsewhere::put_in(state, name, &held.cargo),
        (Action::Ok, None) | (Action::Apply, _) => state.choose_machine_for_new_setup(Some(held.cargo)),
        _ => {}
    }
}
