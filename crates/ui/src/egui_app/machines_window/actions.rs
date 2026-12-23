//! #6570, flow v2 slice 32: the five item actions at the left of the Machines
//! Library page's footer, in the order of flow v2 2.3: New..., Duplicate,
//! Edit..., Import... and More (Set as default, Export..., Show the file,
//! Remove...). The three that open a draft wait while a machine file is open
//! in the editor. The default is a mark in the user's preferences, Export
//! and Remove work on files: none of them queues a command, and a setup
//! keeps its own copy of its machine.
//! Provenance: our own page over the SolidCraft kit's public controls; no
//! HSMWorks material involved.

use std::path::Path;

use egui::{Id, Ui};
use solidcraft_ui_kit::{Action, Tone};

use camcraft_app::machine::draft::MachineDraft;
use camcraft_app::machine::library::{MachineEntry, MachineSource, text_of};
use camcraft_app::machine::store;

use super::library::{EDIT, PICK_FIRST, selected};
use super::rows::GROUPS;
use crate::egui_app::kit_prompt::{self, Labels, Prompt};
use crate::egui_app::layout::{button_enabled, kit_menu};
use crate::egui_app::library_view::item_menu::{entry, show_file};
use crate::egui_app::machine_file_editor::MachineFileEditor;
use crate::egui_app::machines_pane::KINDS;
use crate::state::{CommandKind, State};

/// Import...: a machine file for the active setup (today's "Load other").
pub(crate) const IMPORT_FILE: &str = "Machine file...";
/// Why Import... is shut while the window chooses the machine of a new setup.
const FOR_ACTIVE: &str = "An imported file goes on the active setup: make the new setup first";
/// The entries of More.
pub(crate) const SET_DEFAULT: &str = "Set as default";
pub(crate) const EXPORT: &str = "Export...";
pub(crate) const SHOW_FILE: &str = "Show the file";
pub(crate) const REMOVE: &str = "Remove...";
/// Why More shuts an entry.
pub(crate) const SHIPPED: &str = "A shipped machine is part of CamCraft: it has no file of yours";
const NOT_MINE: &str = "Only a file in your machines folder can be removed here";

/// The library's item actions, at the left of the footer.
pub(crate) fn file_actions(ui: &mut Ui, state: &mut State, host: &str) {
    let free = state.machines_pane.editor.is_none();
    let mut open: Option<Result<MachineDraft, String>> = None;
    ui.add_enabled_ui(free, |ui| {
        let r = kit_menu(ui, (host, "new"), "New...", 0.0, |ui| {
            for kind in KINDS {
                let label = GROUPS.iter().find(|(k, _)| *k == Some(kind)).map_or("", |(_, l)| *l);
                if ui.selectable_label(false, label).clicked() {
                    open = Some(Ok(MachineDraft::blank(kind)));
                }
            }
        });
        r.on_hover_text("A new machine file with the keys its kind requires");
    });
    let picked = selected(&state.machines_pane).cloned();
    let ready = free && picked.is_some();
    if button_enabled(ui, ready, "Duplicate")
        .on_hover_text("A new machine file copied from the selected machine")
        .on_disabled_hover_text("Select a machine to copy")
        .clicked()
        && let Some(e) = &picked
    {
        open = Some(MachineDraft::from_template(&e.source).map_err(|r| r.to_string()));
    }
    if button_enabled(ui, ready, EDIT)
        .on_hover_text("Edit the selected machine file (a shipped one saves as a copy)")
        .on_disabled_hover_text("Select a machine to edit")
        .clicked()
        && let Some(e) = &picked
    {
        open = Some(MachineDraft::open(&e.source).map_err(|r| r.to_string()));
    }
    kit_menu(ui, (host, "import"), "Import...", 0.0, |ui| {
        // An import mounts on the active setup: a pick for a new one has none.
        let why = state.machines_pane.pick.is_some().then_some(FOR_ACTIVE).or(state.browser_refusal_of(&CommandKind::LoadMachineDialog));
        if entry(ui, IMPORT_FILE, why) {
            state.pending.push_back(CommandKind::LoadMachineDialog);
        }
    })
    .on_hover_text("Load a machine file (.mch) for the active setup");
    more(ui, state, host, picked.as_ref());
    let p = &mut state.machines_pane;
    match open {
        Some(Ok(draft)) => {
            p.open_error = None;
            p.editor = Some(MachineFileEditor::new(draft));
        }
        Some(Err(why)) => p.open_error = Some((picked.map_or_else(String::new, |e| e.source.label()), why)),
        None => {}
    }
}

/// The More menu, about the selected machine.
fn more(ui: &mut Ui, state: &mut State, host: &str, picked: Option<&MachineEntry>) {
    let file = picked.and_then(|e| match &e.source {
        MachineSource::File(p) => Some(p.clone()),
        MachineSource::Builtin(_) => None,
    });
    let mine = file.as_ref().is_some_and(|f| state.machines_pane.user_dir.iter().flatten().any(|dir| f.parent() == Some(dir.as_path())));
    let id = picked.map(|e| e.source.mount_path());
    let mut remove = crate::egui_app::panes::input_owner::remove(ui);
    let already = id.is_some() && state.session_prefs.library.default_machine == id;
    kit_menu(ui, (host, "more"), "More", 0.0, |ui| {
        let first = picked.is_none().then_some(PICK_FIRST);
        // The default stands apart from "Use for": no setup changes.
        if entry(ui, SET_DEFAULT, first.or(already.then_some("It is the default already"))) {
            state.session_prefs.library.default_machine = id;
            state.persist_prefs();
        }
        if entry(ui, EXPORT, first)
            && let Some(e) = picked
        {
            export(state, e);
        }
        let shown = file.as_deref().filter(|f| f.is_file());
        if entry(ui, SHOW_FILE, first.or(shown.is_none().then_some(SHIPPED)))
            && let Some(f) = shown
        {
            state.machines_pane.note = show_file(f).err().map(|why| format!("The file does not show: {why}"));
        }
        remove |= entry(ui, REMOVE, first.or((!mine).then_some(NOT_MINE)));
    });
    if remove {
        if mine {
            state.machines_pane.remove = picked.cloned().map(std::sync::Arc::new);
        } else {
            let why = if picked.is_none() { PICK_FIRST } else if file.is_none() { SHIPPED } else { NOT_MINE };
            state.machines_pane.note = Some(why.into());
        }
    }
}

/// A file name for the machine `name`, as Export... offers it.
fn file_name(name: &str) -> String {
    crate::browser_files::file_name(&name.replace(['/', '\\'], "-"), "mch")
}

/// Export...: the machine's file text, as it is, under a name that the user
/// picks (a download in the browser).
fn export(state: &mut State, e: &MachineEntry) {
    let name = file_name(&e.name);
    if state.browser_build {
        let done = text_of(&e.source).and_then(|t| crate::browser_files::offer(&name, t.as_bytes(), "application/json"));
        state.machines_pane.note = Some(done.map_or_else(|why| format!("Not exported: {why}"), |()| format!("Exported {name}")));
        return;
    }
    let picked = crate::file_dialog::FileDialog::new().add_filter("Machine", &["mch"]).set_file_name(name).save_file();
    if let Some(path) = picked {
        export_to(state, e, &path);
    }
}

/// Write the file text of `e` to `path`.
pub(crate) fn export_to(state: &mut State, e: &MachineEntry, path: &Path) {
    let done = text_of(&e.source).and_then(|t| store::export_new(path, &t));
    state.machines_pane.note = Some(done.map_or_else(|why| format!("Not exported: {why}"), |()| format!("Exported {}", path.display())));
}

/// The Remove question: a kit prompt over the window.
pub(crate) fn confirms(ctx: &egui::Context, state: &mut State) {
    let Some(entry) = state.machines_pane.remove.clone() else { return };
    let MachineSource::File(path) = &entry.source else { return };
    let name = &entry.name;
    let ok = kit_prompt::named("Remove", std::slice::from_ref(name));
    let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
    let keys = kit_prompt::takes_keys(state, Prompt::CutRecipe);
    let answer = kit_prompt::ask(ctx, Id::unique("machines-remove-prompt"), ("delete", "Remove from My machines", Tone::Danger), &labels, keys, |ui| {
        kit_prompt::message(ui, format!("Delete the machine file {}? This cannot be undone. A setup that uses the machine keeps its copy.", path.display()));
    });
    match answer {
        Some(Action::Ok) => {
            state.machines_pane.remove = None;
            remove(state, &entry);
        }
        Some(_) => state.machines_pane.remove = None,
        None => {}
    }
}

/// Delete the user's machine file `path`, take its star off and read the
/// catalogue again.
fn remove(state: &mut State, entry: &MachineEntry) {
    let dir = state.machines_pane.user_dir.clone().flatten().unwrap_or_default();
    let note = match store::remove_shown(&dir, entry) {
        Ok(()) => {
            let id = entry.source.mount_path();
            if state.session_prefs.library.machine_is_favorite(&id) {
                super::marks::toggle(state, &id);
            }
            state.machines_pane.list = None;
            format!("Removed {}", entry.name)
        }
        Err(why) => format!("Not removed: {why}"),
    };
    state.machines_pane.note = Some(note);
}
