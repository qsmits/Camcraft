//! Flow v2 slice 41: the three actions of the machine file editor - Save,
//! Save as and Close editor - for the footer of the Machines window, and as a
//! row of the editor in the dock pane, which has no footer.
//! Provenance: our own buttons over our own draft; no HSMWorks material
//! involved.

use egui::Ui;

use super::{EditorOut, MachineFileEditor, Prompt};
use crate::egui_app::layout::{button, button_enabled};

/// The editor's three actions.
pub(crate) const SAVE: &str = "Save machine";
pub(crate) const SAVE_AS: &str = "Save machine as...";
/// Why the two saves are shut.
pub(crate) const BLOCKED: &str = "Save blocked - see Issues";

/// "Save machine": the file the draft came from (it asks first), or Save As
/// for a draft without a file of the user.
pub(crate) fn ask_save(ed: &mut MachineFileEditor) {
    ed.prompt = Some(match (&ed.draft.path, ed.draft.read_only) {
        (Some(p), false) => Prompt::Save(p.clone()),
        _ => Prompt::SaveAs,
    });
}

/// "Close editor": it asks when an edit is not saved. Gives whether the editor
/// can close now.
pub(crate) fn ask_close(ed: &mut MachineFileEditor) -> bool {
    if ed.draft.dirty {
        ed.prompt = Some(Prompt::Discard);
    }
    !ed.draft.dirty
}

/// The actions as a row of the editor (the dock pane has no footer).
pub(super) fn buttons(ui: &mut Ui, ed: &mut MachineFileEditor, out: &mut EditorOut, blocked: bool) {
    ui.horizontal_wrapped(|ui| {
        if button_enabled(ui, !blocked, SAVE).on_hover_text("Write this machine file (asks first)").on_disabled_hover_text(BLOCKED).clicked() {
            ask_save(ed);
        }
        if button_enabled(ui, !blocked, SAVE_AS).on_hover_text("Write a copy to your machines folder").on_disabled_hover_text(BLOCKED).clicked() {
            ed.prompt = Some(Prompt::SaveAs);
        }
        if button(ui, "Close editor").on_hover_text("Leave the editor").clicked() {
            out.close = ask_close(ed);
        }
    });
}
