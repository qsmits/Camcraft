//! Flow v2 slice 41: the three actions of the machine file editor - Save,
//! Save as and Close editor - for the footer of the Machines window, and as a
//! row of the editor in the dock pane, which has no footer.
//! Provenance: our own buttons over our own draft; no HSMWorks material
//! involved.

use std::path::{Path, PathBuf};

use camcraft_app::machine::fields::FieldKind;
use camcraft_app::machine::store::SaveError;
use egui::Ui;

use super::{EditorOut, MachineFileEditor, Prompt};
use crate::egui_app::layout::{button, button_enabled};

/// The editor's three actions.
pub(crate) const SAVE: &str = "Save machine";
pub(crate) const SAVE_AS: &str = "Save machine as...";
/// Where a machine file states its name.
const MODEL: &str = "/general/model";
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

/// The name that Save As gives the machine, so that the copy is not in the
/// list under the name of the one it came from: the typed file name, or, for a
/// shipped machine under the proposed file name, "<name> copy" as Duplicate
/// does. `None` keeps the name: the user typed one in the Model field, or a
/// file of the user keeps its proposed name.
fn own_name(ed: &MachineFileEditor) -> Option<String> {
    let (typed, model) = (ed.save_as_name.trim(), ed.draft.model());
    let typed = typed.strip_suffix(".mch").unwrap_or(typed);
    if model != ed.loaded {
        return None;
    }
    if typed != ed.draft.suggested_name() {
        return Some(typed.to_owned());
    }
    ed.draft.read_only.then(|| format!("{model} copy"))
}

/// Save the draft under the typed name in `dir`. A save that writes nothing
/// leaves the draft as it was.
pub(super) fn save_as(ed: &mut MachineFileEditor, dir: Option<&Path>, replace: bool) -> Result<PathBuf, SaveError> {
    let (file, before) = (ed.save_as_name.clone(), ed.draft.clone());
    if let Some(name) = own_name(ed)
        && ed.draft.set(MODEL, FieldKind::Text, &name).is_err()
    {
        // A file whose name cannot be set keeps its name.
        ed.draft = before.clone();
    }
    let done = ed.draft.save_as(dir, &file, replace);
    if done.is_ok() {
        ed.buffers.remove(MODEL);
        ed.loaded = ed.draft.model();
    } else {
        ed.draft = before;
    }
    done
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

/// The state word of a refusal of a value that the file held (#6300), as a
/// link (flow slice 52f): its reasons are the hover text, and a click gives
/// the cause of the first one's Issues row, for the card to open at.
pub(super) fn refused_link(ui: &mut Ui, ink: egui::Color32, mine: &[&camcraft_app::machine::validate::Refusal]) -> Option<String> {
    let text = egui::RichText::new(super::LOADED_REFUSED).color(ink).underline();
    let r = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
    let why: Vec<String> = mine.iter().map(ToString::to_string).collect();
    let clicked = r.on_hover_text(why.join("\n")).clicked();
    clicked.then(|| why.first().map(|w| crate::egui_app::issues_card::machine_reasons::editor_cause(w))).flatten()
}
