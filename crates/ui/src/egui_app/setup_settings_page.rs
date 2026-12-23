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
/// A machine or post name as a row shows it: no bracketed control, and no
/// maker's word on a name of three words or more ("Picomax 55").
fn short_name(words: &str) -> String {
    let base = words.split(" (").next().unwrap_or(words).trim();
    let parts: Vec<&str> = base.split_whitespace().collect();
    if parts.len() >= 3 { parts[1..].join(" ") } else { base.to_owned() }
}

pub(super) fn summary_rows(ui: &mut Ui, state: &mut State, name: &str) {
    let ctx = Some(name).filter(|n| !n.is_empty());
    let machine = camcraft_app::setup_mount::machine_label(&camcraft_app::setup_mount::machine_of(&state.world, ctx));
    let post = super::panes::status_chips::setup_post_words(&state.world, ctx);
    let mut open = None;
    // Flow slice 51a fix: the card grammar's label column (R1), as every
    // other group of the Setup home; the value at the field column's left
    // and "Change…" at the row's right (R7).
    super::layout::grammar::form(ui, |ui| {
        for (which, words) in [("Machine", machine), ("Post", post)] {
            // The short name (the group header has the long one), the whole
            // name in the hover; "no post yet" is a state, not a name to cut.
            let short = if words == super::panes::status_chips::NO_POST { words.clone() } else { short_name(&words) };
            let clicked = super::layout::grammar::plain_row(ui, which, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let change = ui.link("Change\u{2026}").on_hover_text(format!("Open the {which} window for {name}"));
                    let clicked = super::fields::named(change, &format!("Change {which}")).clicked();
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(short).truncate()).on_hover_text(&words));
                    clicked
                })
                .inner
            });
            if clicked {
                open = Some(which);
            }
        }
    });
    match open {
        Some("Machine") => state.open_machines_library(name),
        Some(_) => state.open_post_library(name),
        None => {}
    }
}
