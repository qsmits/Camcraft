//! Flow v2 slice 33: the item actions of the Post library: a copy of a
//! shipped post becomes the user's own script, starred and selected; Remove
//! asks first; "Use for" is one undo step and closes the window; a script
//! that a setup loaded from any folder is a row.
//! Provenance: our own window law (flow v2 design 2.1 to 2.3); no HSMWorks
//! material involved.
//!
//! Gate map: covers ui::egui_app::post_process_window (actions, pane) and
//! app::post_store.

use std::path::PathBuf;

use camcraft_app::schema::PostRef;

use super::*;
use crate::egui_app::post_process_window::actions;

/// A folder of the user's own posts for one test.
fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-myposts-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    dir
}

fn with_folder(dir: &std::path::Path) -> H {
    let mut h = page_at(Vec2::new(1366.0, 768.0), false);
    h.state_mut().state.post_pane.user_dir = Some(Some(dir.to_path_buf()));
    h.state_mut().state.post_pane.reread();
    h.run_steps(3);
    h
}

fn own_post(h: &H) -> PostRef {
    posting::post_of(&h.state().state.world)
}

/// New... copies the shipped post of a kind; Duplicate copies the selected
/// one. Each copy is a file of the user's folder, starred, selected and under
/// "My posts"; the shipped post and the setup's post stay.
#[test]
fn new_and_duplicate_make_the_users_own_script() {
    let dir = folder("new");
    let mut h = with_folder(&dir);
    let before = own_post(&h);
    pick_menu(&mut h, "New...", "Lathe (from Fanuc Lathe)");
    let first = dir.join("my Fanuc Lathe.cps");
    assert_eq!(std::fs::read_to_string(&first).ok().as_deref(), posting::builtin_post_text("Fanuc Lathe").ok(), "note: {:?}", h.state().state.post_pane.note);
    let id = first.display().to_string();
    assert_eq!(h.state().state.post_pane.selected.as_deref(), Some(id.as_str()));
    assert!(h.state().state.session_prefs.library.post_is_favorite(&id), "an added script is starred");
    let v = view(&h);
    assert_eq!(v.row(&id).map(|(slot, r)| (crate::egui_app::post_process_window::rows::GROUPS[slot], r.refused)), Some(("Lathe", false)), "by its header");
    // The same name again takes a number: no file is ever replaced.
    h.get_by_role_and_label(Role::Button, "Duplicate").click();
    h.run_steps(4);
    assert!(dir.join("my Fanuc Lathe copy.cps").is_file(), "note: {:?}", h.state().state.post_pane.note);
    pick_menu(&mut h, "New...", "Lathe (from Fanuc Lathe)");
    assert!(dir.join("my Fanuc Lathe 2.cps").is_file());
    assert_eq!(own_post(&h), before, "a file action changes no setup");
    assert!(h.state().state.pending.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A shipped post is read-only and is never removed; the user's script is
/// removed after a question that names the setups that use it.
#[test]
fn edit_and_remove_are_for_the_users_own_script_and_remove_asks() {
    let dir = folder("remove");
    let mut h = with_folder(&dir);
    click_post(&mut h, "Fanuc");
    assert!(off(&h, "Edit..."), "a shipped post is read-only");
    h.key_press(egui::Key::Delete);
    h.run_steps(3);
    let pane = &h.state().state.post_pane;
    assert!(pane.remove.is_none() && pane.note.is_some(), "a shipped item explains why it stays");
    h.get_by_role_and_label(Role::ComboBox, "More").click();
    h.run_steps(3);
    assert!(off(&h, actions::REMOVE) && off(&h, actions::SHOW_FILE));
    // Escape ends the menu, not the window.
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().state.post_library_open() && h.query_by_role_and_label(Role::Button, actions::REMOVE).is_none());
    let state = &mut h.state_mut().state;
    actions::add_copy(state, &dir, "shop", posting::builtin_post_text("Fanuc").expect("shipped"));
    let file = dir.join("shop.cps");
    state.pending.push_back(CommandKind::SelectPostFile(file.clone()));
    h.run_steps(5);
    assert_eq!(own_post(&h), PostRef::File(file.display().to_string()), "status: {}", h.state().state.status);
    assert!(!off(&h, "Edit..."));
    h.key_press(egui::Key::Backspace);
    h.run_steps(3);
    assert!(h.query_by_label_contains("Setup1 cannot post until another post is chosen").is_some(), "the question names the setup");
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(3);
    assert!(file.is_file(), "Cancel keeps it");
    pick_menu(&mut h, "More", actions::REMOVE);
    h.get_by_role_and_label(Role::Button, &crate::egui_app::kit_prompt::named("Remove", &["shop.cps".to_owned()])).click();
    h.run_steps(4);
    assert!(!file.exists());
    let id = file.display().to_string();
    assert!(!h.state().state.session_prefs.library.post_is_favorite(&id));
    assert_eq!(view(&h).row(&id).map(|(_, r)| r.cells[STATE].clone()).as_deref(), Some(MISSING), "the setup's row says that the file is gone");
    let _ = std::fs::remove_dir_all(&dir);
}

/// "Use for" sets the post in one undo step and closes the window; the post
/// in use shuts it, and the line beside it says so.
#[test]
fn use_for_closes_the_window_and_is_one_undo_step() {
    let mut h = page_at(Vec2::new(1366.0, 768.0), false);
    let before = own_post(&h);
    h.get_by_label("Setup1 uses this post");
    assert!(off(&h, "Use for Setup1"));
    let (mill, _) = shipped(&h);
    click_post(&mut h, mill);
    h.get_by_role_and_label(Role::Button, "Use for Setup1").click();
    h.run_steps(4);
    assert!(!h.state().state.post_library_open() && h.state().state.post_dialog.is_some(), "the page closes, the Post window is back");
    assert_eq!(own_post(&h), PostRef::Named(mill.to_owned()));
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert_eq!(own_post(&h), before);
    // "Change..." opens the library again, on the post in use.
    h.state_mut().state.open_post_library("Setup1");
    h.run_steps(4);
    assert!(h.get_by_role_and_label(Role::TextInput, lib::SEARCH).accesskit_node().is_focused());
    assert!(off(&h, "Use for Setup1"));
}

/// A script loaded from a folder that is not a post folder is on the disk: its
/// row says "in use", never "file missing".
#[test]
fn a_script_loaded_from_any_folder_is_a_row_in_use() {
    let dir = folder("loaded");
    let file = dir.join("elsewhere.cps");
    std::fs::write(&file, posting::builtin_post_text("Fanuc").expect("shipped")).expect("write");
    let mut h = page_at(Vec2::new(1366.0, 768.0), false);
    h.state_mut().state.pending.push_back(CommandKind::SelectPostFile(file.clone()));
    h.run_steps(5);
    let id = file.display().to_string();
    assert_eq!(view(&h).row(&id).map(|(_, r)| (r.cells[STATE].clone(), r.refused)), Some((IN_USE.to_owned(), false)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The page starts on Favourites when a listed post is starred, else on All;
/// the setup's own post keeps its row under each source.
#[test]
fn the_page_starts_on_the_starred_posts() {
    let mut h = page_at(Vec2::new(1280.0, 720.0), false);
    assert_eq!(h.state().state.post_pane.browse.source, 0, "no star: All");
    let (mill, _) = shipped(&h);
    let own = posting::post_name(&own_post(&h)).expect("named").to_owned();
    h.state_mut().state.session_prefs.library.star_post(mill);
    h.state_mut().state.post_window = None;
    h.state_mut().state.open_post_library("Setup1");
    h.run_steps(4);
    assert_eq!(SOURCES[h.state().state.post_pane.browse.source], "Favourites");
    for (source, words) in SOURCES.iter().enumerate() {
        h.state_mut().state.post_pane.browse.source = source;
        h.run_steps(2);
        assert!(view(&h).row(&own).is_some(), "{words}: the setup's post shows");
    }
}

/// The keyboard works in the footer: Enter on a focused button presses it, and
/// never the primary. "Change..." opens the library without an old search.
#[test]
fn enter_presses_the_focused_footer_button_and_a_new_visit_has_no_old_search() {
    let dir = folder("enter");
    let mut h = with_folder(&dir);
    let before = own_post(&h);
    let (mill, _) = shipped(&h);
    click_post(&mut h, mill);
    h.get_by_role_and_label(Role::Button, "Duplicate").focus();
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert!(dir.join(format!("{mill} copy.cps")).is_file(), "Enter pressed Duplicate: {:?}", h.state().state.post_pane.note);
    assert!(own_post(&h) == before && h.state().state.post_library_open(), "and not the primary");
    h.state_mut().state.post_pane.browse.query = "no such post".to_owned();
    h.state_mut().state.post_window = None;
    h.state_mut().state.open_post_library("Setup1");
    h.run_steps(4);
    assert!(h.state().state.post_pane.browse.query.is_empty() && h.state().state.post_pane.selected.is_some(), "the post in use is selected");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A shipped post that asks for its control has no copy: the page says so in
/// one sentence, writes no file and leaves the setup's post.
#[test]
fn a_post_that_needs_its_control_says_so_and_writes_nothing() {
    let dir = folder("needs-control");
    let mut h = with_folder(&dir);
    let before = own_post(&h);
    let text = posting::builtin_post_text("Heidenhain Klartext").expect("shipped");
    actions::add_copy(&mut h.state_mut().state, &dir, "Heidenhain Klartext copy", text);
    h.run_steps(3);
    assert_eq!(h.state().state.post_pane.note.as_deref(), Some(actions::NEEDS_CONTROL));
    assert_eq!(std::fs::read_dir(&dir).map(|d| d.count()).ok(), Some(0), "nothing was written");
    assert_eq!(own_post(&h), before);
    // What the sentence offers is true: each post of "New..." can be copied.
    for from in crate::egui_app::machines_pane::KINDS.into_iter().filter_map(actions::template) {
        let text = posting::builtin_post_text(from).expect("shipped");
        assert_eq!(camcraft_app::post_store::runs_alone(text), Ok(()), "{from}");
    }
    let broken = "description = \"x\";\nfunction onOpen() { throw new Error(\"no\"); }\n";
    actions::add_copy(&mut h.state_mut().state, &dir, "broken", broken);
    let note = h.state().state.post_pane.note.clone().unwrap_or_default();
    assert!(note.starts_with("Not saved: ") && note != actions::NEEDS_CONTROL && note.lines().count() == 1, "{note}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A script whose name is older than the name check is a row like any other,
/// and its copy gets a name that every system takes.
#[cfg(unix)]
#[test]
fn a_script_with_an_older_name_is_a_row_and_its_copy_is_saved() {
    let dir = folder("older-name");
    let text = posting::builtin_post_text("Fanuc").expect("shipped");
    let long = "p".repeat(220);
    for name in ["con.old", long.as_str()] {
        std::fs::write(dir.join(format!("{name}.cps")), text).expect("write");
    }
    let mut h = with_folder(&dir);
    for name in ["con.old", long.as_str()] {
        assert!(h.query_all_by_label_contains(name).next().is_some(), "{name} is a row");
        let state = &mut h.state_mut().state;
        actions::add_copy(state, &dir, name, text);
        let note = state.post_pane.note.clone().unwrap_or_default();
        assert!(note.starts_with("Saved "), "{name}: {note}");
    }
    for file in ["my con.old.cps".to_owned(), format!("{}.cps", "p".repeat(160))] {
        assert!(dir.join(&file).is_file(), "{file}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn libs_red_s17_old_remove_keeps_a_replacement_post() {
    let dir = folder("replacement");
    let mut h = with_folder(&dir);
    actions::add_copy(&mut h.state_mut().state, &dir, "shop", posting::builtin_post_text("Fanuc").expect("shipped"));
    let file = dir.join("shop.cps");
    h.run_steps(5);
    pick_menu(&mut h, "More", actions::REMOVE);
    std::fs::remove_file(&file).expect("removed elsewhere");
    let new = posting::builtin_post_text("Fanuc Lathe").expect("replacement");
    std::fs::write(&file, new).expect("replaced");
    h.get_by_role_and_label(Role::Button, "Remove shop.cps").click();
    h.run_steps(4);
    assert!(std::fs::read_to_string(&file).is_ok_and(|text| text == new), "the replacement was removed");
    assert!(h.state().state.post_pane.note.as_deref().is_some_and(|s| s.contains("Refresh")));
    let _ = std::fs::remove_dir_all(&dir);
}
