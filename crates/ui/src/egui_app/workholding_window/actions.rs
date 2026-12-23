//! Workholding library slice 42b: the five item actions at the left of the
//! Workholding window's footer, in the order of flow v2 2.3: New… (the
//! dialogs of today, which place an item in the setup), Duplicate (a copy in
//! My fixtures), Edit… (the editor in the detail card's place; a shipped
//! entry is read-only), Import… (a fixture file, or a model of this
//! document) and More (place a saved shape by position, Remove). Library
//! edits are file edits, asked first where they cannot be undone; nothing
//! here changes the document.
//! Provenance: our own actions over `camcraft_app::fixture_library` and the
//! SolidCraft kit's menu buttons; no HSMWorks material involved.

use egui::{Id, Ui};
use solidcraft_ui_kit::{Action, Tone};

use camcraft_app::fixture_library::{self, LibraryItem};

use super::rows::{Entry, What};
use super::{add, editor, reread};
use crate::egui_app::kit_prompt::{self, Labels, Prompt};
use crate::egui_app::layout::{button_enabled, kit_menu};
use crate::state::{CommandKind, State};

/// The New… menu: the dialogs of today, each for one kind.
const NEW: [&str; 4] = ["Built-in vise…", "Fixture plate…", "Accessory…", "Profile fixture…"];
/// New… > the editor of a new zero-point system (slice 42j): a library
/// item, not a fixture of the setup.
pub(crate) const NEW_SYSTEM: &str = "Zero-point system…";
/// The words of a shipped entry's Edit….
pub(crate) const READ_ONLY: &str = "A shipped item is read-only: Duplicate it, then edit the copy";

/// The footer's left slot.
pub(crate) fn item_actions(ui: &mut Ui, state: &mut State, setup: &str) {
    let host = "workholding-actions";
    let mut queue: Option<CommandKind> = None;
    let free = state.workholding.editor.is_none();
    let mut system = false;
    kit_menu(ui, (host, "new"), "New...", 0.0, |ui| {
        for (k, label) in NEW.iter().enumerate() {
            if ui.selectable_label(false, *label).clicked() {
                let s = setup.to_owned();
                queue = Some(match k {
                    0 => CommandKind::BuiltinViseDialog(s),
                    1 => CommandKind::FixturePlateDialog(s),
                    2 => CommandKind::AccessoryDialog(s),
                    _ => CommandKind::ProfileFixtureDialog(s),
                });
            }
        }
        system = ui.add_enabled(free, egui::Button::selectable(false, NEW_SYSTEM)).clicked();
    })
    .on_hover_text("Add a new vise, plate, accessory or profile to the setup with its own figures, or a zero-point system to the library");
    if system {
        state.workholding.editor = Some(editor::Draft::new_system());
    }
    let picked = add::selected(state).cloned();
    if button_enabled(ui, free && picked.is_some(), "Duplicate")
        .on_hover_text("A copy in My fixtures that you can edit")
        .on_disabled_hover_text(add::PICK_FIRST)
        .clicked()
        && let Some(e) = &picked
    {
        duplicate(state, e);
    }
    let mine = picked.as_ref().filter(|e| !e.shipped);
    let edit = button_enabled(ui, free && mine.is_some(), "Edit...")
        .on_hover_text("Edit the name, the note and the figures of this item")
        .on_disabled_hover_text(if picked.is_some() { READ_ONLY } else { add::PICK_FIRST });
    if edit.clicked()
        && let Some(e) = mine
    {
        state.workholding.editor = Some(editor::Draft::of(e));
    }
    kit_menu(ui, (host, "import"), "Import...", 0.0, |ui| {
        if ui.selectable_label(false, "Fixture file…").clicked() {
            import_file(state);
        }
        if ui.selectable_label(false, "From a model of this document…").clicked() {
            queue = Some(CommandKind::FixtureLibrarySaveDialog(setup.to_owned()));
        }
    });
    let mut remove = crate::egui_app::panes::input_owner::remove(ui);
    kit_menu(ui, (host, "more"), "More", 0.0, |ui| {
        let shape = picked.as_ref().filter(|e| matches!(e.what, What::Mesh { .. }));
        if ui.add_enabled(shape.is_some(), egui::Button::selectable(false, "Place by position…")).clicked()
            && let Some(e) = shape
        {
            state.open_fixture_library_insert(setup.to_owned());
            if let Some(crate::state::FixtureLibDialog::Insert(d)) = state.fixture_lib.as_mut() {
                d.selected = Some(e.name.clone());
            }
            state.workholding.window = None;
        }
        remove |= ui.add_enabled(mine.is_some(), egui::Button::selectable(false, "Remove…")).clicked();
    });
    if remove {
        if let Some(e) = mine {
            state.workholding.remove = Some(std::sync::Arc::new(e.clone()));
        } else {
            let why = if picked.is_none() { add::PICK_FIRST } else { READ_ONLY };
            state.workholding.note = Some(why.into());
        }
    }
    if let Some(cmd) = queue {
        state.pending.push_back(cmd);
        state.workholding.window = None;
    }
}

/// A name for a copy of `name` that the library does not hold yet.
fn free_name(state: &State, name: &str) -> String {
    let taken = |n: &str| state.workholding.list.as_ref().is_some_and(|l| l.iter().any(|e| !e.shipped && e.name == n));
    let first = format!("{name} copy");
    (2..1000).map(|k| format!("{first} {k}")).find(|n| !taken(n)).filter(|_| taken(&first)).unwrap_or(first)
}

/// Duplicate `e` into the user's library file and select the copy.
fn duplicate(state: &mut State, e: &Entry) {
    let name = free_name(state, &e.name);
    let done = state.fixture_library_path().and_then(|path| {
        let r = match &e.what {
            What::Item(kind) => fixture_library::add_item(&path, LibraryItem { name: name.clone(), note: e.note.clone(), kind: kind.clone(), fits: e.fits.clone() }, false),
            What::Mesh { original, .. } => {
                let mut copy = original.as_ref().clone();
                copy.name.clone_from(&name);
                fixture_library::add_entries(&path, vec![copy], false)
            }
        };
        r.map_err(|err| err.to_string())
    });
    if done.is_ok() {
        super::star_added(state, std::slice::from_ref(&name));
    }
    finish(state, done.map(|()| format!("Duplicated as {name}")), Some(&name));
}

/// Import… > Fixture file…: each entry of another library file whose name
/// this library does not hold yet.
fn import_file(state: &mut State) {
    let Some(file) = crate::file_dialog::FileDialog::new().add_filter("Fixture library", &[fixture_library::EXTENSION]).pick_file() else { return };
    let done = state.fixture_library_path().and_then(|path| {
        let other = fixture_library::load_library(&file).map_err(|e| e.to_string())?;
        let unread: String = other.unread.iter().map(|u| format!("; not imported: {}", u.why)).collect();
        let change = fixture_library::change_library(&path, |lib| {
            let (mut added, mut kept) = (Vec::new(), 0_usize);
            for f in other.fixtures {
                if lib.has(&f.name) { kept += 1 } else { added.push(f.name.clone()); lib.fixtures.push(f) }
            }
            for i in other.items {
                if lib.has(&i.name) { kept += 1 } else { added.push(i.name.clone()); lib.items.push(i) }
            }
            Ok((added, kept))
        });
        change.map(|(added, kept)| (added, kept, unread)).map_err(|e| e.to_string())
    });
    let done = done.map(|(added, kept, unread)| {
        super::star_added(state, &added);
        format!("Imported {} items; {kept} kept their name in the library already{unread}", added.len())
    });
    finish(state, done, None);
}

/// After a file edit: the outcome in the window's note line, the catalogue
/// read again, `select` selected.
pub(super) fn finish(state: &mut State, done: Result<String, String>, select: Option<&str>) {
    let note = match done {
        Ok(words) => words,
        Err(why) => format!("Not done: {why}"),
    };
    reread(state, select);
    state.workholding.note = Some(note);
}

/// The Remove question: a kit prompt over the window.
pub(crate) fn confirms(ctx: &egui::Context, state: &mut State) {
    let Some(shown) = state.workholding.remove.clone() else { return };
    let name = &shown.name;
    let ok = kit_prompt::named("Remove", std::slice::from_ref(name));
    let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
    let keys = kit_prompt::takes_keys(state, Prompt::FixtureLibrary);
    let answer = kit_prompt::ask(ctx, Id::unique("workholding-remove-prompt"), ("delete", "Remove from the library", Tone::Danger), &labels, keys, |ui| {
        kit_prompt::message(ui, format!("Remove '{name}' from My fixtures? This edits the file and cannot be undone."));
    });
    match answer {
        Some(Action::Ok) => {
            state.workholding.remove = None;
            let done = state.fixture_library_path().and_then(|p| {
                fixture_library::change_library(&p, |lib| {
                    shown.check_original(lib)?;
                    lib.items.retain(|e| e.name != *name);
                    lib.fixtures.retain(|e| e.name != *name);
                    Ok(())
                }).map_err(|e| e.to_string())
            });
            if done.is_ok() && state.session_prefs.library.fixture_is_favorite(&format!("mine:{name}")) {
                super::library::toggle(state, &format!("mine:{name}"));
            }
            finish(state, done.map(|()| format!("Removed {name}")), None);
        }
        Some(_) => state.workholding.remove = None,
        None => {}
    }
}
