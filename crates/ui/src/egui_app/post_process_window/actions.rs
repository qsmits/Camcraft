//! Flow v2 slice 33: the five item actions at the left of the Post library's
//! footer, in the order of flow v2 2.3: New... (a copy of the shipped post of
//! a kind, as the user's own script), Duplicate, Edit... (the user's own
//! script in the system's editor; a shipped post is read-only), Import... and
//! More (Set as default, Use the shipped default, Show the file, Remove...).
//! The user's scripts are files of the user posts folder (`post_store`), the
//! folder that the MCP tool `save_post` writes. File actions queue no
//! command; "Import..." and "Use the shipped default" queue the commands that
//! the old picker queued.
//! Provenance: our own page over the SolidCraft kit's public controls; no
//! HSMWorks material involved.

use std::path::{Path, PathBuf};

use egui::{Id, Ui};
use solidcraft_ui_kit::{Action, Tone};

use camcraft_app::machine::Kind;
use camcraft_app::post_library::{PostEntry, PostSource};
use camcraft_app::schema::PostRef;
use camcraft_app::{post_store, posting, session_files};

use super::library::PICK_FIRST;
use crate::egui_app::kit_prompt::{self, Labels, Prompt};
use crate::egui_app::layout::{button_enabled, kit_menu};
use crate::egui_app::library_view::item_menu::{entry, open_file, show_file};
use crate::egui_app::machines_pane::KINDS;
use crate::egui_app::machines_window::rows::GROUPS as KIND_GROUPS;
use crate::state::{CommandKind, State};

pub(crate) const IMPORT_FILE: &str = "Post script (.cps)...";
pub(crate) const SET_DEFAULT: &str = "Set as default";
pub(crate) const BUILT_IN: &str = "Use the shipped default";
pub(crate) const SHOW_FILE: &str = "Show the file";
pub(crate) const REMOVE: &str = "Remove...";
pub(crate) const READ_ONLY: &str = "A shipped post is read-only: Duplicate it, then edit the copy";
const NO_FOLDER: &str = "There is no folder for your own posts here";
const NOT_MINE: &str = "Only a script in your posts folder can be removed here";
const NO_FILE: &str = "A shipped post is part of CamCraft: it has no file of yours";

/// The shipped post that a new script of `kind` starts from: the generic one
/// of that kind, else the first one that serves it. The Agie post is no
/// template: its files are not written by a script alone.
pub(crate) fn template(kind: Kind) -> Option<&'static str> {
    let serving = || posting::BUILTINS.iter().map(|(n, _)| *n).filter(|n| posting::post_serves(n, kind) && *n != posting::agie::POST);
    serving().find(|n| n.starts_with("Generic")).or_else(|| serving().next())
}

/// The library's item actions, at the left of the footer.
pub(crate) fn item_actions(ui: &mut Ui, state: &mut State, host: &str) {
    let folder = state.post_pane.user_dir();
    let mut copy: Option<(String, String)> = None;
    kit_menu(ui, (host, "new"), "New...", 0.0, |ui| {
        for kind in KINDS {
            let Some(from) = template(kind) else { continue };
            let label = KIND_GROUPS.iter().find(|(k, _)| *k == Some(kind)).map_or("", |(_, l)| *l);
            if entry(ui, &format!("{label} (from {from})"), folder.is_none().then_some(NO_FOLDER))
                && let Ok(text) = posting::builtin_post_text(from)
            {
                copy = Some((format!("my {from}"), text.to_owned()));
            }
        }
    })
    .on_hover_text("Your own copy of the shipped post of a machine kind");
    let picked = state.post_pane.selected_entry().cloned();
    let why = if picked.is_none() { PICK_FIRST } else { NO_FOLDER };
    if button_enabled(ui, picked.is_some() && folder.is_some(), "Duplicate")
        .on_hover_text("A copy in My posts that you can edit")
        .on_disabled_hover_text(why)
        .clicked()
        && let Some(e) = &picked
    {
        match text_of(e) {
            Ok(text) => copy = Some((e.name.trim_end_matches(".cps").to_owned() + " copy", text)),
            Err(why) => state.post_pane.note = Some(format!("Not duplicated: {why}")),
        }
    }
    let script = picked.as_ref().and_then(file_of).filter(|p| p.is_file());
    let why = if picked.is_none() { PICK_FIRST } else { READ_ONLY };
    if button_enabled(ui, script.is_some(), "Edit...")
        .on_hover_text("Open the script in the editor that your system uses for it")
        .on_disabled_hover_text(why)
        .clicked()
        && let Some(path) = &script
    {
        let done = open_file(path);
        state.post_pane.note = Some(done.map_or_else(|why| format!("The script does not open: {why}"), |()| "Save the script in your editor, then press Refresh".to_owned()));
    }
    kit_menu(ui, (host, "import"), "Import...", 0.0, |ui| {
        if entry(ui, IMPORT_FILE, state.browser_refusal_of(&CommandKind::SelectPostDialog)) {
            state.pending.push_back(CommandKind::SelectPostDialog);
        }
    })
    .on_hover_text("Load a post script for the active setup");
    more(ui, state, host, (picked.as_ref(), script.as_deref(), folder.as_deref()));
    if let (Some((name, text)), Some(dir)) = (copy, folder) {
        add_copy(state, &dir, &name, &text);
    }
}

/// The script file of `e`, if it has one.
fn file_of(e: &PostEntry) -> Option<PathBuf> {
    match &e.source {
        PostSource::File(p) => Some(p.clone()),
        PostSource::Builtin | PostSource::Session => None,
    }
}

/// The script's text.
fn text_of(e: &PostEntry) -> Result<String, String> {
    match &e.source {
        PostSource::Builtin => posting::builtin_post_text(&e.id).map(str::to_owned),
        PostSource::File(_) | PostSource::Session => session_files::read_post(&e.id).map_err(|e| e.to_string()),
    }
}

/// The More menu, about the selected post.
fn more(ui: &mut Ui, state: &mut State, host: &str, (picked, script, folder): (Option<&PostEntry>, Option<&Path>, Option<&Path>)) {
    let id = picked.map(|e| e.id.clone());
    let already = id.is_some() && state.session_prefs.library.default_post == id;
    let first = picked.is_none().then_some(PICK_FIRST);
    let mut remove = crate::egui_app::panes::input_owner::remove(ui);
    let mine = script.is_some_and(|p| p.parent().is_some() && p.parent() == folder);
    kit_menu(ui, (host, "more"), "More", 0.0, |ui| {
        if entry(ui, SET_DEFAULT, first.or(already.then_some("It is the default already"))) {
            state.session_prefs.library.default_post = id;
            state.persist_prefs();
        }
        let is_file = matches!(posting::post_of(&state.world), PostRef::File(_));
        if entry(ui, BUILT_IN, (!is_file).then_some("The setup uses a shipped post already")) {
            state.pending.push_back(CommandKind::SelectPostBuiltin);
        }
        if entry(ui, SHOW_FILE, first.or(script.is_none().then_some(NO_FILE)))
            && let Some(p) = script
        {
            state.post_pane.note = show_file(p).err().map(|why| format!("The file does not show: {why}"));
        }
        remove |= entry(ui, REMOVE, first.or((!mine).then_some(NOT_MINE)));
    });
    if remove {
        if let Some(path) = script.filter(|_| mine) {
            if let Some(seen) = state.post_pane.scripts.get(path) {
                state.post_pane.remove = Some((path.to_owned(), seen.clone()));
            } else {
                state.post_pane.note = Some("The post could not be read. Press Refresh before removing it.".into());
            }
        } else {
            let why = first.unwrap_or(if script.is_none() { NO_FILE } else { NOT_MINE });
            state.post_pane.note = Some(why.into());
        }
    }
}

/// Save `text` as a new script of the user's folder, star it and select it. A
/// name that is taken gets a number; no file is ever replaced.
pub(crate) fn add_copy(state: &mut State, dir: &Path, name: &str, text: &str) {
    let plain = camcraft_app::file_name::usable(&name.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') { c } else { '-' }).collect::<String>());
    let taken = |n: &str| dir.join(format!("{n}.cps")).exists();
    let free = if taken(&plain) { (2..1000).map(|k| format!("{plain} {k}")).find(|n| !taken(n)).unwrap_or_else(|| plain.clone()) } else { plain };
    match post_store::save(dir, &free, text, false) {
        Ok((path, _)) => {
            let id = path.display().to_string();
            if state.session_prefs.library.star_post(&id) {
                state.persist_prefs();
            }
            let p = &mut state.post_pane;
            p.reread();
            p.browse.show_all();
            // The copy can be for another machine: the filter must not hide it.
            p.browse.set_open(super::rows::OTHERS, true);
            p.selected = Some(id.clone());
            p.reveal = Some(id.clone());
            p.note = Some(format!("Saved {free}.cps in My posts"));
            super::library::open_group_of(state, &id);
        }
        Err(why) => state.post_pane.note = Some(not_saved(text, &why)),
    }
}

/// Why a copy of a shipped post is not saved: the app takes a post file only
/// when it also runs without a machine, and this one asks for its control.
pub(crate) const NEEDS_CONTROL: &str = "Not saved: this post runs only with the control of its machine, so a copy could not be selected. \
    Use it as it is: the control comes from the machine, its options are on the page \"This setup\". For a post of your own, start from one in \"New...\".";

/// What the page says of a copy that was not written, in one line: never the
/// trace of the script.
fn not_saved(text: &str, why: &str) -> String {
    let shipped = posting::BUILTINS.iter().any(|(n, _)| posting::builtin_post_text(n).is_ok_and(|t| t == text));
    if shipped && post_store::runs_alone(text).is_err() {
        return NEEDS_CONTROL.to_owned();
    }
    format!("Not saved: {}", why.lines().next().unwrap_or_default().trim())
}

/// The Remove question: a kit prompt over the window.
pub(crate) fn confirms(ctx: &egui::Context, state: &mut State) {
    let Some((path, seen)) = state.post_pane.remove.clone() else { return };
    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    let ok = kit_prompt::named("Remove", std::slice::from_ref(&name));
    let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
    let keys = kit_prompt::takes_keys(state, Prompt::CutRecipe);
    let users = users_of(state, &path);
    let answer = kit_prompt::ask(ctx, Id::unique("posts-remove-prompt"), ("delete", "Remove from My posts", Tone::Danger), &labels, keys, |ui| {
        let after = if users.is_empty() { String::new() } else { format!(" {} cannot post until another post is chosen.", users.join(", ")) };
        kit_prompt::message(ui, format!("Delete the post script {}? This cannot be undone.{after}", path.display()));
    });
    match answer {
        Some(Action::Ok) => {
            state.post_pane.remove = None;
            let dir = state.post_pane.user_dir().unwrap_or_default();
            let done = post_store::remove(&dir, &path, &seen);
            if done.is_ok() {
                let id = path.display().to_string();
                if state.session_prefs.library.post_is_favorite(&id) {
                    state.session_prefs.library.toggle_post(&id);
                    state.persist_prefs();
                }
                state.post_pane.reread();
            }
            state.post_pane.note = Some(done.map_or_else(|why| format!("Not removed: {why}"), |()| format!("Removed {name}")));
        }
        Some(_) => state.post_pane.remove = None,
        None => {}
    }
}

/// The setups that post with the script `path`.
fn users_of(state: &State, path: &Path) -> Vec<String> {
    let id = path.display().to_string();
    super::rows::used(state).into_iter().filter(|(post, _)| *post == id).map(|(_, setup)| setup).collect()
}
