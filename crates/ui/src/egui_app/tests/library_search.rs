//! A search in a library looks in all items, whatever source is picked
//! (coordinator, 23 Dec): one pin for each library that has sources, through
//! the real search field. The favourites stand first in the result; an empty
//! box gives the source back; a filter of the user stays on, and an empty list
//! says in a link how many it hides.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::library_view, machines_window,
//! post_process_window, workholding_window and tool_library_dialog.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::machines_pane::click_steps;
use super::*;
use crate::egui_app::library_view::{SEARCH_ALL, more_words};
use crate::egui_app::machines_window::library as machines;
use crate::egui_app::post_process_window::library as posts;
use crate::egui_app::tool_library_dialog::{holder_shelf, holders, list as tools, shelf_rows};
use crate::egui_app::workholding_window::{library as workholding, rows as items};
use crate::state::CommandKind;

type H = Harness<'static, ShellUi>;

fn shell() -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    let st = &mut h.state_mut().state;
    st.machines_pane.user_dir = Some(None);
    st.post_pane.user_dir = Some(None);
    st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(3);
    h
}

fn tools_page(page: &str) -> H {
    let mut h = shell();
    h.get_by_role_and_label(Role::Button, "Tools").click();
    h.run_steps(4);
    let at = h.get_by_role_and_label(Role::Tab, page).rect().center();
    click_steps(&mut h, at);
    h
}

fn is_row(h: &H, name: &str) -> bool {
    let starts = |n: Option<String>| n.is_some_and(|l| l.starts_with(name));
    h.query_all_by_label_contains(name).any(|n| n.accesskit_node().role() == Role::Button && starts(n.accesskit_node().label()))
}

fn segment(h: &H) -> bool {
    h.query_all_by_role_and_label(Role::Button, "Shipped").next().is_some()
}

fn search(h: &mut H, field: &str, words: &str) {
    h.get_by_role_and_label(Role::TextInput, field).focus();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, field).type_text(words);
    h.run_steps(5);
}

/// `name` is no row under the picked source; the search finds it; Escape gives
/// the source and its rows back.
fn pin(h: &mut H, field: &str, words: &str, name: &str) {
    assert!(!is_row(h, name) && segment(h), "{name} is not in the picked source");
    search(h, field, words);
    assert!(is_row(h, name), "the search for {words:?} finds {name}");
    assert!(h.query_by_label(SEARCH_ALL).is_some() && !segment(h), "the header says where it looks");
    h.key_press(egui::Key::Escape);
    h.run_steps(5);
    assert!(segment(h) && h.query_by_label(SEARCH_ALL).is_none(), "the sources are back");
    assert!(!is_row(h, name), "and so are their rows");
}

/// Press the link of the empty list: `name` was hidden and is a row then.
fn lift(h: &mut H, name: &str, hidden: usize) {
    assert!(hidden > 0 && !is_row(h, name), "{name} is hidden by a filter");
    h.get_by_label(&more_words(hidden)).click();
    h.run_steps(5);
    assert!(is_row(h, name), "the link shows {name}");
}

#[test]
fn a_search_in_the_machines_looks_in_all_of_them_favourites_first() {
    let mut h = shell();
    h.state_mut().state.session_prefs.library.favorite_machines = vec![camcraft_app::posting::builtin_path("Tormach 770M")];
    h.state_mut().state.open_machines_library("Setup1");
    h.run_steps(4);
    pin(&mut h, machines::SEARCH, "picomax", "Fehlmann Picomax 55");
    search(&mut h, machines::SEARCH, "mill");
    let v = h.state().state.machines_pane.rows.view();
    let first = v.groups.first().and_then(|g| g.rows.first()).expect("a row");
    assert!(first.favorite && v.groups.iter().map(|g| g.rows.len()).sum::<usize>() > 1, "the starred one is first: {}", first.key);
}

#[test]
fn a_search_in_the_posts_looks_in_all_of_them_and_says_what_the_machine_hides() {
    let mut h = shell();
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(camcraft_app::machine::library::MachineSource::Builtin("Haas DM-1")));
    h.run_steps(4);
    h.state_mut().state.session_prefs.library.favorite_posts = vec!["Haas".to_owned()];
    h.state_mut().state.open_post_library("Setup1");
    h.state_mut().state.post_pane.show_all = true;
    h.run_steps(4);
    pin(&mut h, posts::SEARCH, "tinyg", "TinyG");
    h.state_mut().state.post_pane.show_all = false;
    search(&mut h, posts::SEARCH, "tinyg");
    let hidden = h.state().state.post_pane.rows.view().more;
    lift(&mut h, "TinyG", hidden);
    assert!(h.state().state.post_pane.show_all, "Show all posts is on");
}

#[test]
fn a_search_in_the_tools_looks_in_all_of_them_and_says_what_fits_hides() {
    let mut h = tools_page("Library");
    h.state_mut().state.session_prefs.library.favorite_tools = vec!["shipped:EM-0800-4FL".to_owned()];
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.shelf.of_mut(crate::state::ToolSource::Catalog).browse.source = shelf_rows::FAVOURITES;
    }
    h.run_steps(4);
    pin(&mut h, tools::SEARCH, "em-0600", "EM-0600-4FL");
    search(&mut h, tools::SEARCH, "end mill");
    let v = h.state().state.tool_list.shelf.view();
    assert_eq!(v.groups.first().and_then(|g| g.rows.first()).map(|r| r.name.as_str()), Some("EM-0800-4FL"), "the starred one is first");
    // A tool of another machine kind: the check hides it.
    let all = h.state_mut().state.tool_hits(crate::state::ToolSource::Catalog, "").rows.clone();
    let to = shelf_rows::target(&h.state().state);
    let other = all.iter().find(|r| !shelf_rows::fits(r, &to)).expect("a tool for another machine").name.clone();
    h.state_mut().state.tool_search = other.clone();
    h.run_steps(4);
    let hidden = h.state().state.tool_list.shelf.view().more;
    lift(&mut h, &other, hidden);
}

#[test]
fn a_search_in_the_holders_looks_in_all_of_them() {
    let mut h = tools_page("Holders");
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        // "In project": no tool of the seed is in a holder of the library.
        v.holders.browse.source = holder_shelf::SOURCES.len() - 1;
    }
    h.run_steps(4);
    pin(&mut h, holders::SEARCH, "bt40 er32", "BT40 ER32");
}

#[test]
fn a_search_in_the_workholding_looks_in_all_items_and_says_what_the_stock_hides() {
    let dir = std::env::temp_dir().join(format!("camcraft-library-search-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut h = shell();
    let st = &mut h.state_mut().state;
    st.fixture_lib_dir = Some(dir.clone());
    st.session_prefs.library.favorite_fixtures = vec!["shipped:Vise 150 mm".to_owned()];
    st.pending.push_back(CommandKind::FixtureLibraryInsertDialog("Setup1".into()));
    h.run_steps(4);
    assert_eq!(h.state().state.workholding.browse.source, items::FAVOURITES);
    h.state_mut().state.workholding.fits = false;
    h.run_steps(3);
    pin(&mut h, workholding::SEARCH, "self-centering", "Vise 52 mm self-centering");
    // The stock of the seed is 64 wide: that vise opens to 38.5.
    h.state_mut().state.workholding.fits = true;
    search(&mut h, workholding::SEARCH, "52 mm self-centering");
    let hidden = h.state().state.workholding.rows.view_now().more;
    lift(&mut h, "Vise 52 mm self-centering", hidden);
    assert!(!h.state().state.workholding.fits, "the check is off");
    let _ = std::fs::remove_dir_all(&dir);
}
