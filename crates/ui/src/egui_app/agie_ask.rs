//! The wire job's questions in shop words (flow slice 52f), on the Setup home
//! of a wire setup (Tools) and on the Wire Contour page (Tool, Passes):
//! - the native Agie post with no quality on the machine asks for the
//!   quality name that the control uses; a choice writes its condition row
//!   to the machine of this document (one `EditMachineApply`, one undo step),
//!   and then offers the existing "Save machine as" road;
//! - another wire machine with no condition asks for one, with a button that
//!   opens the machine editor at its conditions;
//! - a wire that the Agie qualities are not measured for is named before
//!   Generate, by the rule that the job check refuses on (`agie::wire_fits`).
//!
//! Provenance: our own page design over our own Agie quality table
//! (`posting::agie`); no vendor text.

use egui::Ui;

use camcraft_app::machine::library::{self, MachineSource};
use camcraft_app::machine::{Kind, Machine, draft::MachineDraft};
use camcraft_app::posting::agie;
use camcraft_app::{model, setup, setup_mount};

use crate::state::{CommandKind, State};

use super::layout::{self, grammar};

/// The ask of a native Agie setup without a quality.
pub(crate) const ASK: &str = "Choose the quality name that you use on your control";
/// The row of the quality dropdown, and its accessible name.
pub(crate) const QUALITY: &str = "Quality";
/// The dropdown before a choice.
pub(crate) const NOT_CHOSEN: &str = "(not chosen)";
/// A quality the user does not find in the list: the honest road.
pub(crate) const OTHER: &str = "This post knows only these four qualities. For another quality, choose the Generic ISO Wire EDM post and add a condition with the offset from the technology table of your control.";
/// The offer after a choice on a shipped machine.
pub(crate) const KEEP: &str = "The quality is in this document only. Save the machine as your own file, so that the next job has it.";
/// The button of that offer: it opens the "Save machine as" of the Machines window.
pub(crate) const SAVE_OWN: &str = "Save this machine as your own\u{2026}";
/// The ask of another wire machine without a condition.
pub(crate) const NO_CONDITION: &str = "Add a cutting condition: read the offset from the technology table of your control";
/// Its button: the machine editor, at the conditions.
pub(crate) const OPEN_CONDITIONS: &str = "Open the conditions";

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
/// setup, a condition on another wire setup, and after a choice on a
/// shipped machine the "Save machine as" offer. `draft` (the Wire Contour
/// page) also takes the chosen condition into a draft that names none.
/// Gives the condition id that was chosen this frame.
pub(super) fn draw(ui: &mut Ui, state: &mut State, ctx: Option<&str>) -> Option<String> {
    let (path, m) = wire_machine(state, ctx)?;
    let stated = m.edm.as_ref().is_some_and(|e| !e.conditions.is_empty());
    if !native(state, ctx) {
        if !stated {
            grammar::warning(ui, NO_CONDITION);
            if layout::kit_button(ui, true, false, OPEN_CONDITIONS).on_hover_text("Open the machine editor at its conditions").clicked() {
                reveal_conditions(ui.ctx());
                state.pending.push_back(CommandKind::EditMachineDialog);
            }
        }
        return None;
    }
    if agie::states_a_quality(&m) {
        if path.starts_with(&camcraft_app::posting::builtin_path("")) {
            grammar::line(ui, KEEP);
            if layout::kit_button(ui, true, false, SAVE_OWN).clicked() {
                save_own(state, ctx, &path, &m);
            }
        }
        return None;
    }
    grammar::warning(ui, ASK);
    let mut names: Vec<String> = vec![NOT_CHOSEN.to_owned()];
    names.extend(agie::QUALITIES.iter().map(|q| agie::quality_words(*q)));
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut idx = 0;
    layout::prop_row(ui, QUALITY, |ui| {
        let r = layout::kit_dropdown(ui, "agie_quality", &mut idx, &refs, ui.available_width());
        super::fields::named(r, QUALITY)
    });
    grammar::line(ui, &gap_line());
    grammar::line(ui, OTHER);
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
        grammar::warning(ui, &wire_line(name, t.diameter));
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

/// The existing "Save machine as" road (the Machines window's file editor),
/// on a copy of the shipped machine that holds the conditions of the mounted
/// one: the library page, the editor and its Save As question.
fn save_own(state: &mut State, ctx: Option<&str>, path: &str, m: &Machine) {
    let Some(source) = library::builtins().into_iter().map(|e| e.source).find(|s| s.mount_path() == path) else { return };
    let Some(draft) = own_draft(&source, m) else {
        *state.status = "the machine copy could not be made".to_owned();
        return;
    };
    state.open_machines_library(ctx.unwrap_or_default());
    let mut ed = super::machine_file_editor::MachineFileEditor::new(draft);
    ed.prompt = Some(super::machine_file_editor::Prompt::SaveAs);
    state.machines_pane.editor = Some(ed);
}

/// A new file from `source` with the conditions of `m`. The conditions are
/// held in mm; `None` for a file that states another length unit.
fn own_draft(source: &MachineSource, m: &Machine) -> Option<MachineDraft> {
    let mut draft = MachineDraft::from_template(source).ok()?;
    let mm = draft.value().pointer("/kinematics/default/units/length").and_then(serde_json::Value::as_str) == Some("mm");
    let conditions = serde_json::to_value(&m.edm.as_ref()?.conditions).ok()?;
    let edm = draft.value_mut().get_mut("edm").and_then(serde_json::Value::as_object_mut).filter(|_| mm)?;
    edm.insert("conditions".to_owned(), conditions);
    Some(draft)
}
