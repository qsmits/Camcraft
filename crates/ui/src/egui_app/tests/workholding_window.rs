//! Workholding library slice 42b: the Workholding window through the real
//! shell. The Fixtures node's "Insert from library…" opens it on Library
//! (the setup holds nothing); a shipped vise is read-only, "Add to the
//! setup" places it as one undo step and closes the window; Duplicate
//! writes a copy into the user's library file, which the editor changes;
//! the sources split shipped and own entries; a still frame builds no rows.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::workholding_window, app::fixture_library.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;
use crate::egui_app::workholding_window::{Page, actions::READ_ONLY, rows};

type H = Harness<'static, ShellUi>;

/// A shell whose fixture library is a folder of its own, with the window
/// open on its Library page for the implicit setup.
fn open(tag: &str) -> (H, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("camcraft-workholding-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut h = shell_harness();
    h.state_mut().state.fixture_lib_dir = Some(dir.clone());
    h.state_mut().state.pending.push_back(CommandKind::FixtureLibraryInsertDialog(String::new()));
    h.run_steps(4);
    (h, dir)
}

/// Click the button (a list row is one) named `label`: a row's name cell
/// is a label of the same words.
fn click(h: &mut H, label: &str) {
    // The lowest: the window's own "Save" stands under the app bar's.
    if let Some(n) = h.query_all_by_role_and_label(Role::Button, label).max_by(|a, b| a.rect().bottom().total_cmp(&b.rect().bottom())) {
        n.scroll_to_me();
    }
    h.run_steps(6);
    let at = lowest(h, label).unwrap_or_else(|| panic!("no button {label:?}")).center();
    super::machines_pane::click_steps(h, at);
}

fn lowest(h: &H, label: &str) -> Option<egui::Rect> {
    h.query_all_by_role_and_label(Role::Button, label).map(|n| n.rect()).max_by(|a, b| a.bottom().total_cmp(&b.bottom()))
}

fn selected(h: &H) -> Option<String> {
    let p = &h.state().state.workholding;
    p.selected.and_then(|i| p.list.as_ref()?.get(i)).map(|e| e.name.clone())
}

fn off(h: &H, label: &str) -> bool {
    h.get_by_role_and_label(Role::Button, label).accesskit_node().is_disabled()
}

fn vises(h: &H) -> Vec<String> {
    let w = &h.state().state.world;
    camcraft_app::fixture::tagged(w, None)
        .into_iter()
        .filter_map(|(_, e)| camcraft_app::fixture::def_of(w, &e)?.vise.map(|v| v.size))
        .collect()
}

#[test]
fn insert_from_library_opens_the_window_on_its_library_with_the_shipped_items() {
    let (h, dir) = open("opens");
    let p = &h.state().state.workholding;
    assert_eq!(p.window.as_deref(), Some(""), "the window is open for the setup");
    assert_eq!(p.page, Page::Library, "the setup holds nothing: the library first");
    assert!(h.state().state.fixture_lib.is_none(), "not the old insert dialog");
    assert!(h.query_all_by_label("Workholding").next().is_some() && h.query_all_by_label("Search workholding").next().is_some());
    assert!(h.query_all_by_label("Vise 3 in").next().is_some(), "the vises group is open");
    assert!(off(&h, "Add to the setup"), "nothing picked yet");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn add_to_the_setup_places_the_picked_vise_as_one_undo_step_and_closes() {
    let (mut h, dir) = open("add");
    click(&mut h, "Vise 200 mm");
    assert_eq!(selected(&h).as_deref(), Some("Vise 200 mm"));
    assert!(off(&h, "Edit..."), "a shipped item is read-only: {READ_ONLY}");
    let before = vises(&h);
    click(&mut h, "Add to the setup");
    h.run_steps(4);
    assert!(h.state().state.workholding.window.is_none(), "Add closes the window");
    let after = vises(&h);
    assert_eq!(after.len(), before.len() + 1, "one vise more: {after:?}");
    assert!(after.iter().any(|s| s == "200 mm"));
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert_eq!(vises(&h), before, "one undo takes it back");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn duplicate_writes_a_copy_that_the_editor_changes_and_the_sources_split_them() {
    let (mut h, dir) = open("dup");
    click(&mut h, "Vise 125 mm");
    click(&mut h, "Duplicate");
    assert_eq!(selected(&h).as_deref(), Some("Vise 125 mm copy"), "the copy is selected");
    let path = camcraft_app::fixture_library::library_path(&dir);
    let lib = camcraft_app::fixture_library::load_library(&path).expect("the file reads");
    assert_eq!(lib.items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Vise 125 mm copy"]);
    assert!(!off(&h, "Edit..."), "the copy can be edited");
    click(&mut h, "Edit...");
    let d = h.state_mut().state.workholding.editor.as_mut().expect("the editor is open");
    d.name = "Shop vise".into();
    if let Some(camcraft_app::fixture_library::ItemKind::Vise(p)) = d.kind.as_mut() {
        p.max_opening = 150.0;
    }
    h.run_steps(2);
    click(&mut h, "Save");
    assert!(h.state().state.workholding.editor.is_none(), "Save closes the editor");
    let lib = camcraft_app::fixture_library::load_library(&path).expect("the file reads");
    let item = lib.items.first().expect("one item");
    assert_eq!(item.name, "Shop vise");
    assert!(matches!(&item.kind, camcraft_app::fixture_library::ItemKind::Vise(p) if p.max_opening == 150.0));
    let shown = |h: &mut H, source: usize| {
        h.state_mut().state.workholding.browse.source = source;
        h.run_steps(3);
        let view = h.state().state.workholding.rows.view_now();
        view.groups.iter().flat_map(|g| g.rows.iter().map(|r| r.cells[rows::NAME].clone())).collect::<Vec<_>>()
    };
    assert_eq!(shown(&mut h, rows::MINE), ["Shop vise"]);
    assert!(!shown(&mut h, rows::SHIPPED).contains(&"Shop vise".to_owned()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_still_frame_builds_no_rows_and_a_search_builds_them_once() {
    let (mut h, dir) = open("cache");
    h.run_steps(3);
    let builds = h.state().state.workholding.rows.builds;
    h.run_steps(5);
    assert_eq!(h.state().state.workholding.rows.builds, builds, "still frames read the cache");
    h.state_mut().state.workholding.browse.query = "plate".into();
    h.run_steps(5);
    assert_eq!(h.state().state.workholding.rows.builds, builds + 1, "one build for the new search");
    let _ = std::fs::remove_dir_all(dir);
}

/// Slice 42c: a star is a line of the preferences, not a command; the
/// window starts on Favourites once a star exists; a copy the user makes is
/// starred.
#[test]
fn a_star_is_a_preference_and_the_window_starts_on_favourites() {
    let (mut h, dir) = open("stars");
    assert_eq!(h.state().state.workholding.browse.source, rows::ALL, "no star yet: All");
    click(&mut h, "Vise 150 mm");
    click(&mut h, crate::egui_app::library_view::list::ADD);
    let marks = h.state().state.session_prefs.library.favorite_fixtures.clone();
    assert_eq!(marks, ["shipped:Vise 150 mm"]);
    assert!(h.state().state.pending.is_empty(), "a star is not a command");
    click(&mut h, "Duplicate");
    assert!(h.state().state.session_prefs.library.fixture_is_favorite("mine:Vise 150 mm copy"), "a copy is starred");
    h.state_mut().state.workholding.window = None;
    h.run_steps(2);
    h.state_mut().state.pending.push_back(CommandKind::FixtureLibraryInsertDialog(String::new()));
    h.run_steps(4);
    assert_eq!(h.state().state.workholding.browse.source, rows::FAVOURITES, "a star exists: Favourites first");
    let view = h.state().state.workholding.rows.view_now();
    let names: Vec<String> = view.groups.iter().flat_map(|g| g.rows.iter().map(|r| r.cells[rows::NAME].clone())).collect();
    assert_eq!(names, ["Vise 150 mm", "Vise 150 mm copy"]);
    let _ = std::fs::remove_dir_all(dir);
}
