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

/// A blank shell with one part `dx` x `dy` x 30 in Setup1, its stock the
/// same box, and the window open for Setup1.
fn job(tag: &str, dx: f64, dy: f64) -> (H, std::path::PathBuf) {
    use camcraft_app::commands::{CreateSetup, ImportModel, SetStock};
    use camcraft_app::geometry::{Point3, cube};
    let dir = std::env::temp_dir().join(format!("camcraft-workholding-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank());
    {
        let st = &mut h.state_mut().state;
        st.fixture_lib_dir = Some(dir.clone());
        let w = &st.world;
        st.history.execute(w, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(dx, dy, 30.0))));
        st.history.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
        let stock = camcraft_app::stock::StockShape::Box { dx, dy, dz: 30.0 };
        st.history.execute(w, SetStock::new(w, stock, camcraft_app::schema::Location::default()).expect("stock"));
        st.doc_version += 1;
        st.pending.push_back(CommandKind::FixtureLibraryInsertDialog("Setup1".into()));
    }
    h.run_steps(4);
    (h, dir)
}

fn shown_names(h: &H) -> Vec<String> {
    let view = h.state().state.workholding.rows.view_now();
    view.groups.iter().flat_map(|g| g.rows.iter().map(|r| r.cells[rows::NAME].clone())).collect()
}

/// Slice 42d: "Fits the stock" is on for a setup with stock; a vise that
/// holds the stock in neither turn is hidden and the count line says so;
/// the Fit cell names the turn; a vise that holds it only turned offers
/// "Turn the part 90° and add", which turns the part and places the vise in
/// one undo step.
#[test]
fn fits_the_stock_hides_what_does_not_open_and_turns_the_part_to_add() {
    let (mut h, dir) = job("fits", 100.0, 180.0);
    assert!(h.state().state.workholding.fits, "on: the setup has a stock");
    assert!(h.query_by_label("Fits the stock 100.000 × 180.000").is_some(), "the check names the stock");
    let names = shown_names(&h);
    assert!(!names.contains(&"Vise 52 mm self-centering".to_owned()), "opens 38.5, the stock is 100 and 180: hidden");
    assert!(names.contains(&"Vise 100 mm".to_owned()), "opens 110: holds the 100 side");
    let view = h.state().state.workholding.rows.view_now();
    assert!(view.count.contains("vises do not open to 100.000 mm"), "{}", view.count);
    let fit = |h: &H, name: &str| {
        let v = h.state().state.workholding.rows.view_now();
        v.groups.iter().flat_map(|g| g.rows.iter()).find(|r| r.cells[rows::NAME] == name).map(|r| r.cells[rows::FIT].clone())
    };
    assert_eq!(fit(&h, "Vise 125 mm").as_deref(), Some("part turned 90°"), "opens 160: only turned");
    assert_eq!(fit(&h, "Vise 200 mm").as_deref(), Some("as it stands"), "opens 260");
    h.state_mut().state.workholding.fits = false;
    h.run_steps(3);
    assert!(shown_names(&h).contains(&"Vise 52 mm self-centering".to_owned()), "one click lifts the check");
    assert_eq!(fit(&h, "Vise 52 mm self-centering").as_deref(), Some("does not fit"));
    click(&mut h, "Vise 125 mm");
    assert!(h.query_by_label("Fits with the part turned 90°: 100.000 mm between the jaws, opens 160.000 mm").is_some(), "the verdict names both sizes");
    click(&mut h, crate::egui_app::workholding_window::add::TURN_AND_ADD);
    h.run_steps(4);
    let w = &h.state().state.world;
    assert_eq!(camcraft_app::commands::vise_turn_place::part_turn(w, "Setup1"), Some(90), "the part turned");
    assert_eq!(camcraft_app::fixture::tagged(w, Some("Setup1")).len(), 1, "and the vise is placed");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    let w = &h.state().state.world;
    assert!(camcraft_app::fixture::tagged(w, Some("Setup1")).is_empty(), "one undo takes both back");
    assert_eq!(camcraft_app::commands::vise_turn_place::part_turn(w, "Setup1"), Some(0));
    let _ = std::fs::remove_dir_all(dir);
}

/// Slice 42e: "Save set-up…" on "This setup" writes the vise, the parallels
/// and the stock's seat as one starred library row; "Add to Setup1" puts
/// the whole stack back in one undo step.
#[test]
fn a_saved_set_up_comes_back_as_one_undo_step() {
    use camcraft_app::commands::{AccessoryPlacement, InsertAccessory, InsertVise, VisePlacement};
    let (mut h, dir) = job("setup", 150.0, 100.0);
    {
        let st = &mut h.state_mut().state;
        st.workholding.window = None;
        let w = &st.world;
        let v = camcraft_app::vise::size("125 mm").expect("125").half_open();
        let ins = InsertVise::new(w, &v, Some("Setup1"), VisePlacement::FitStock).expect("vise");
        let name = ins.name().to_owned();
        st.history.execute(w, ins);
        let par = camcraft_app::accessory::Accessory::default_of("parallels").expect("parallels");
        let placement = AccessoryPlacement::UnderStockInVise { vise: name, above: 5.0 };
        st.history.execute(w, InsertAccessory::new(w, &par, Some("Setup1"), placement).expect("parallels"));
        st.doc_version += 1;
        st.pending.push_back(CommandKind::FixtureLibraryInsertDialog("Setup1".into()));
    }
    h.run_steps(4);
    assert_eq!(h.state().state.workholding.page, Page::Setup, "the setup holds workholding: This setup first");
    click(&mut h, crate::egui_app::workholding_window::setup_page::SAVE);
    let name = "Set-up Vise 125 mm on parallels";
    assert_eq!(selected(&h).as_deref(), Some(name), "the set-up is selected on the Library page");
    assert!(h.state().state.session_prefs.library.fixture_is_favorite(&format!("mine:{name}")), "and starred");
    for _ in 0..2 {
        h.state_mut().state.pending.push_back(CommandKind::Undo);
        h.run_steps(3);
    }
    assert!(camcraft_app::fixture::tagged(&h.state().state.world, Some("Setup1")).is_empty(), "the setup is empty again");
    click(&mut h, "Add to Setup1");
    h.run_steps(3);
    let w = &h.state().state.world;
    assert_eq!(camcraft_app::fixture::tagged(w, Some("Setup1")).len(), 2, "the vise and the parallels");
    let top = camcraft_app::model::stock_world_aabb_for(w, Some("Setup1")).expect("stock").max.z;
    let jaws = camcraft_app::vise_jaws::jaw_top_z(w, Some("Setup1")).expect("jaws");
    assert!((top - jaws - 5.0).abs() < 1e-6, "the stock stands 5 over the jaws again: {}", top - jaws);
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(camcraft_app::fixture::tagged(&h.state().state.world, Some("Setup1")).is_empty(), "one undo takes the stack back");
    let _ = std::fs::remove_dir_all(dir);
}

/// Click the one node named `label`, whatever its role (a menu row, a
/// segment, a drop-down).
fn click_any(h: &mut H, label: &str) {
    let at = h.query_all_by_label(label).map(|n| n.rect()).max_by(|a, b| a.top().total_cmp(&b.top())).unwrap_or_else(|| panic!("nothing named {label:?}")).center();
    super::machines_pane::click_steps(h, at);
    h.run_steps(3);
}

/// Pick `option` of the choice `name`: a segment, or a row of its menu when
/// the segments do not fit the column.
fn choose(h: &mut H, name: &str, option: &str) {
    if h.query_all_by_label(option).next().is_none() {
        let n = h.query_all_by_role_and_label(Role::ComboBox, name).next().map(|n| n.scroll_to_me());
        assert!(n.is_some(), "no choice {name:?}");
        h.run_steps(6);
        let at = h.get_by_role_and_label(Role::ComboBox, name).rect().center();
        super::machines_pane::click_steps(h, at);
        h.run_steps(3);
    } else if let Some(n) = h.query_all_by_label(option).last() {
        n.scroll_to_me();
        h.run_steps(6);
    }
    click_any(h, option);
}

/// Slice 42j: New… > Zero-point system… opens the editor of a system that is
/// not in the file before Save; Save writes and stars it. A system is not
/// placed: the primary says why. A vise that states the system under Fits
/// carries a copy of its figures and is listed on the system's card.
#[test]
fn a_user_defines_a_zero_point_system_and_a_vise_that_fits_it() {
    use camcraft_app::fixture_library::system::{Datum, Pattern};
    use crate::egui_app::workholding_window::{actions::NEW_SYSTEM, editor::NEW_NAME, system};
    let (mut h, dir) = open("system");
    let path = camcraft_app::fixture_library::library_path(&dir);
    click_any(&mut h, "New...");
    click_any(&mut h, NEW_SYSTEM);
    assert!(h.query_by_label("New zero-point system").is_some(), "the editor is open");
    assert!(!path.exists(), "nothing is written before Save");
    choose(&mut h, "Pattern", "Studs");
    choose(&mut h, "Datum", "First stud");
    let d = h.state_mut().state.workholding.editor.as_mut().expect("the editor is open");
    let Some(camcraft_app::fixture_library::ItemKind::System(s)) = d.kind.as_mut() else { panic!("a system") };
    assert_eq!((s.datum, s.turns), (Datum::FirstStud, 2), "two studs come onto themselves in two turns");
    let Pattern::Studs { spacing_x, .. } = &mut s.pattern else { panic!("the pattern is studs") };
    *spacing_x = 5.0;
    h.run_steps(2);
    let why = "the stud spacing in X 5.000 mm must be more than the stud diameter 20.000 mm";
    assert!(h.query_by_label(why).is_some(), "the form says what is wrong before Save");
    click(&mut h, "Save");
    assert!(h.state().state.workholding.editor.is_some() && !path.exists(), "a system that breaks its law is not written");
    if let Some(camcraft_app::fixture_library::ItemKind::System(s)) = h.state_mut().state.workholding.editor.as_mut().and_then(|d| d.kind.as_mut()) {
        s.pattern = Pattern::Studs { columns: 2, rows: 1, spacing_x: 80.0, spacing_y: 100.0 };
    }
    h.run_steps(2);
    click(&mut h, "Save");
    assert_eq!(selected(&h).as_deref(), Some(NEW_NAME), "the new system is selected");
    assert!(h.state().state.session_prefs.library.fixture_is_favorite(&format!("mine:{NEW_NAME}")), "and starred");
    assert!(off(&h, "Add to the setup"), "a system is not placed: {}", system::NOT_PLACED);

    click(&mut h, "Vise 125 mm");
    click(&mut h, "Duplicate");
    click(&mut h, "Edit...");
    let at = h.get_by_role_and_label(Role::ComboBox, "Fits").rect().center();
    super::machines_pane::click_steps(&mut h, at);
    h.run_steps(3);
    // The menu's row, not the system's own row in the list.
    let pick = h.query_all_by_label(NEW_NAME).map(|n| n.rect()).find(|r| r.x_range().contains(at.x)).expect("the menu lists the system");
    super::machines_pane::click_steps(&mut h, pick.center());
    h.run_steps(3);
    click(&mut h, "Save");
    let lib = camcraft_app::fixture_library::load_library(&path).expect("the file reads");
    let fits = lib.items.iter().find(|i| i.name == "Vise 125 mm copy").and_then(|i| i.fits.clone()).expect("the vise states its system");
    assert_eq!(fits.name, NEW_NAME);
    assert!(matches!(fits.system.pattern, Pattern::Studs { spacing_x, .. } if spacing_x == 80.0), "with a copy of the figures");
    assert!(h.query_by_label("Zero point").is_some(), "its card has the section");
    click(&mut h, "Duplicate");
    let lib = camcraft_app::fixture_library::load_library(&path).expect("the file reads");
    assert_eq!(lib.items.iter().filter(|i| i.fits.is_some()).count(), 2, "a duplicate keeps what it fits");
    click(&mut h, NEW_NAME);
    assert!(h.query_by_label("Vise 125 mm copy, Vise 125 mm copy copy").is_some(), "the system's card lists the items that fit it");
    let _ = std::fs::remove_dir_all(dir);
}

/// Slice 42k: the shipped shank holder stands in its own group; a copy with
/// the shop's own figures goes under the stock as one undo step.
#[test]
fn a_shank_holder_of_the_shop_is_added_under_the_stock() {
    use camcraft_app::accessory::{Accessory, shank};
    use camcraft_app::fixture_library::ItemKind;
    let (mut h, dir) = job("shank", 30.0, 20.0);
    h.state_mut().state.workholding.browse.set_open(rows::HOLDERS, true);
    h.run_steps(3);
    click(&mut h, "Shank holder");
    assert!(h.query_by_label("Stock 30.000 × 20.000 on the end of a Ø20.000 mm shank").is_some(), "a fact on the card, no verdict");
    click(&mut h, "Duplicate");
    click(&mut h, "Edit...");
    if let Some(ItemKind::Accessory(Accessory::ShankHolder(s))) = h.state_mut().state.workholding.editor.as_mut().and_then(|d| d.kind.as_mut()) {
        s.shank_length = 45.0;
    }
    h.run_steps(2);
    click(&mut h, "Save");
    click(&mut h, "Add to Setup1");
    h.run_steps(3);
    let w = &h.state().state.world;
    let placed: Vec<_> = camcraft_app::fixture::tagged(w, Some("Setup1"));
    let [(name, e)] = placed.as_slice() else { panic!("one fixture: {}", placed.len()) };
    let def = camcraft_app::fixture::def_of(w, e).and_then(|d| d.accessory).expect("an accessory");
    assert_eq!(shank::of(&def).map(|s| s.shank_length), Some(45.0), "{name} has the copy's figures");
    let pose = camcraft_app::model::transform_of(w, e).unwrap_or_default();
    assert!(camcraft_app::commands::shank_turn::seated(w, Some("Setup1"), &pose));
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(camcraft_app::fixture::tagged(&h.state().state.world, Some("Setup1")).is_empty(), "one undo step");
    let _ = std::fs::remove_dir_all(dir);
}
