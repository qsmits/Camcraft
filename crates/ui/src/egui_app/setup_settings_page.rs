//! The machine and the post of a setup, one line each, and the titles of the
//! parts of the Setup home that came from the old Settings page (#1440): how
//! the part sits, and the workholding limit of a turning setup. Machine and
//! post are chosen in their own windows (#6570, #6571).
//!
//! Provenance: our own layout over the `layout` form helpers; no vendor
//! material.

use egui::Ui;

use crate::state::State;

/// How the part sits in the setup (in the Work zero group).
pub(super) const ORIENTATION: &str = "Part orientation";
/// The workholding limit, drawn for a turning setup (or one that states a limit).
pub(super) const HOLDING_GROUP: &str = "Largest speed";
/// The one line under "Part orientation" saying what the group does.
pub(super) const ORIENT_HELP: &str = "How the part sits in this setup; each way has its own Apply.";

/// #6570: the setup's machine and post, one line each, with "Change..." that
/// opens the window of that choice. A summary, not a picker: no command.
pub(super) fn summary_rows(ui: &mut Ui, state: &mut State, name: &str) {
    let ctx = Some(name).filter(|n| !n.is_empty());
    let machine = camcraft_app::setup_mount::machine_label(&camcraft_app::setup_mount::machine_of(&state.world, ctx));
    let post = camcraft_app::posting::post_ref_label(&camcraft_app::setup_mount::post_of(&state.world, ctx));
    let mut open = None;
    for (which, words) in [("Machine", machine), ("Post", post)] {
        solidcraft_ui_kit::row(ui, which, |ui| {
            // The button first: a long machine name then runs out at the edge, never over the button.
            let change = super::layout::button(ui, "Change...").on_hover_text(format!("Open the {which} window for {name}"));
            if super::fields::named(change, &format!("Change {which}")).clicked() {
                open = Some(which);
            }
            solidcraft_ui_kit::text(ui, &words, solidcraft_ui_kit::Text::Inline);
        });
    }
    match open {
        Some("Machine") => state.open_machines_window(name),
        Some(_) => state.open_post_window(name),
        None => {}
    }
}
