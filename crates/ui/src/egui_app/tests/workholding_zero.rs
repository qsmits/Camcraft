//! Workholding library slices 42j and 42k through the real shell: a user
//! defines a zero-point system, a vise states that it fits it, and a shank
//! holder of the shop goes under the stock.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::workholding_window, app::fixture_library.

use super::*;

/// Click the one node named `label`, whatever its role (a menu row, a
/// segment, a drop-down).
fn click_any(h: &mut H, label: &str) {
    let at = h.query_all_by_label(label).map(|n| n.rect()).max_by(|a, b| a.top().total_cmp(&b.top())).unwrap_or_else(|| panic!("nothing named {label:?}")).center();
    crate::egui_app::tests::machines_pane::click_steps(h, at);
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
        crate::egui_app::tests::machines_pane::click_steps(h, at);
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
    assert!(h.query_by_label(system::FOR_NOW).is_some() && system::FOR_NOW.contains("not checked for collisions"), "the editor says it is no collision body");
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
    assert!(h.query_by_label(system::FOR_NOW).is_some(), "its card says it too");
    assert!(off(&h, "Add to the setup"), "a system is not placed: {}", system::NOT_PLACED);

    click(&mut h, "Vise 125 mm");
    click(&mut h, "Duplicate");
    click(&mut h, "Edit...");
    let at = h.get_by_role_and_label(Role::ComboBox, "Fits").rect().center();
    crate::egui_app::tests::machines_pane::click_steps(&mut h, at);
    h.run_steps(3);
    // The menu's row, not the system's own row in the list.
    let pick = h.query_all_by_label(NEW_NAME).map(|n| n.rect()).find(|r| r.x_range().contains(at.x)).expect("the menu lists the system");
    crate::egui_app::tests::machines_pane::click_steps(&mut h, pick.center());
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
    assert!(camcraft_app::commands::shank_turn::seated(w, Some("Setup1"), shank::of(&def).expect("a holder"), &pose));
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(camcraft_app::fixture::tagged(&h.state().state.world, Some("Setup1")).is_empty(), "one undo step");
    let _ = std::fs::remove_dir_all(dir);
}
