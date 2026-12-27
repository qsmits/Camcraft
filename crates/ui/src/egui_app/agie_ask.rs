//! The wire job's questions in shop words, on the Wire Contour page (Tool,
//! Passes):
//! - the native Agie post with no quality on the machine asks for the
//!   quality name that the control uses; a choice writes its condition row
//!   to the machine of this document (one `EditMachineApply`, one undo step);
//! - another wire machine with no condition asks for one, with a button that
//!   opens the machine editor at its conditions;
//! - a wire that the Agie qualities are not measured for is named before
//!   Generate, by the rule that the job check refuses on (`agie::wire_fits`).
//!
//! Provenance: our own page design over our own Agie quality table
//! (`posting::agie`); no vendor text.

use egui::Ui;

use camcraft_app::machine::{Kind, Machine};
use camcraft_app::posting::agie;
use camcraft_app::{model, setup, setup_mount};

use crate::state::{CommandKind, State};

use super::layout;

/// The ask of a native Agie setup without a quality.
pub(crate) const ASK: &str = "Choose the quality name that you use on your control";
/// The row of the quality dropdown, and its accessible name.
pub(crate) const QUALITY: &str = "Quality";
/// The dropdown before a choice.
pub(crate) const NOT_CHOSEN: &str = "(not chosen)";
/// A quality the user does not find in the list: the honest road.
pub(crate) const OTHER: &str = "This post knows only these four qualities. For another quality, choose the Generic ISO Wire EDM post and add a condition with the offset from the technology table of your control.";
/// The ask of another wire machine without a condition.
pub(crate) const NO_CONDITION: &str = "Add a cutting condition: read the offset from the technology table of your control";
/// Its button: the machine editor, at the conditions.
pub(crate) const OPEN_CONDITIONS: &str = "Open the conditions";

fn warning(ui: &mut Ui, words: &str) {
    solidcraft_ui_kit::status_line(ui, words, solidcraft_ui_kit::StatusTone::Warning);
}

/// The grey line under the dropdown: what the gap of the row is for.
pub(crate) fn gap_line() -> String {
    let gap = agie::condition_for(agie::Quality::Ccb030).gap.unwrap_or_default();
    format!("The control sets the real offset; CamCraft uses a preview gap of {gap} mm to draw the path.")
}

/// The line of a wire that the Agie qualities are not measured for.
pub(crate) fn wire_line(name: &str, diameter: f64) -> String {
    format!("The Agie post knows its qualities for a {:.2} mm wire only; {name} is {diameter:.2} mm", agie::WIRE_MM)
}

/// The mounted machine of `ctx` when it is the one the commands reach (the
/// active setup's) and it cuts with a wire.
fn wire_machine(state: &State, ctx: Option<&str>) -> Option<(String, Machine)> {
    let w = &state.world;
    if setup::effective(w, ctx) != setup::effective(w, setup::active(w).as_deref()) || setup_mount::kind_of_setup(w, ctx) != Kind::WireEdm {
        return None;
    }
    let (path, m) = setup_mount::machine_of(w, ctx);
    m.map(|m| (path, m))
}

/// Whether setup `ctx` posts with the native Agie post.
fn native(state: &State, ctx: Option<&str>) -> bool {
    agie::is_native(&setup_mount::post_of(&state.world, ctx))
}

/// The ask of the setup `ctx`, if it has one: the quality on a native Agie
/// setup, a condition on another wire setup. Gives the condition id that was chosen this frame.
fn draw(ui: &mut Ui, state: &mut State, ctx: Option<&str>) -> Option<String> {
    let (path, m) = wire_machine(state, ctx)?;
    let stated = m.edm.as_ref().is_some_and(|e| !e.conditions.is_empty());
    if !native(state, ctx) {
        if !stated {
            warning(ui, NO_CONDITION);
            if layout::kit_button(ui, true, false, OPEN_CONDITIONS).on_hover_text("Open the machine editor at its conditions").clicked() {
                reveal_conditions(ui.ctx());
                state.pending.push_back(CommandKind::EditMachineDialog);
            }
        }
        return None;
    }
    if agie::states_a_quality(&m) {
        return None;
    }
    warning(ui, ASK);
    let mut names: Vec<String> = vec![NOT_CHOSEN.to_owned()];
    names.extend(agie::QUALITIES.iter().map(|q| agie::quality_words(*q)));
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut idx = 0;
    layout::prop_row(ui, QUALITY, |ui| {
        let r = layout::kit_dropdown(ui, "agie_quality", &mut idx, &refs, ui.available_width());
        super::fields::named(r, QUALITY)
    });
    layout::note(ui, gap_line());
    layout::note(ui, OTHER);
    let q = idx.checked_sub(1).and_then(|i| agie::QUALITIES.get(i)).copied()?;
    let machine = agie::with_quality(&m, q)?;
    state.pending.push_back(CommandKind::EditMachineApply { path, machine: Box::new(machine) });
    Some(agie::condition_for(q).id)
}

/// The Wire Contour page's ask: as [`draw`], and a chosen condition goes into
/// the page draft when it names none (Apply makes it a command).
pub(super) fn draw_for_draft(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let Some(id) = draw(ui, state, ctx) else { return };
    if let camcraft_app::operation::OpParams::WireContour(w) = &mut state.op_ui.params
        && w.condition.is_empty()
    {
        w.condition = id;
    }
}

/// The line of the wire `name`, when the post is the native Agie post and the
/// wire is not the one its qualities are measured for.
pub(super) fn wire_note(ui: &mut Ui, state: &State, ctx: Option<&str>, name: &str) {
    if name.is_empty() || !native(state, ctx) {
        return;
    }
    let tool = model::find_by_name(&state.world, name).and_then(|e| model::tool_of(&state.world, &e));
    if let Some(t) = tool.filter(|t| !agie::wire_fits(t.diameter)) {
        warning(ui, &wire_line(name, t.diameter));
    }
}

/// The one-shot ask that the machine editor scrolls to its conditions.
fn reveal_id() -> egui::Id {
    egui::Id::unique("camcraft.agie_ask.reveal_conditions")
}

fn reveal_conditions(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(reveal_id(), true));
}

/// Called where the machine editor draws its conditions: scroll there once.
pub(super) fn conditions_here(ui: &mut Ui) {
    if ui.ctx().data_mut(|d| d.remove_temp::<bool>(reveal_id())).unwrap_or(false) {
        ui.scroll_to_cursor(Some(egui::Align::TOP));
    }
}

#[cfg(test)]
#[path = "agie_ask_tests.rs"]
mod tests;
