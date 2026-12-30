//! #9758, #8640: the View menu stands in the bar beside File, always, with
//! each card on or off, the Ribbon, the group Debug, Panel setups… and
//! Reset to default. Every test works by real clicks on the bar's controls.
//! Gate map: covers ui::egui_app::panes (app_bar_view, view_menus), ui::egui_app::workspace.
//! Provenance: our own tests over our own bar; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use super::*;
use crate::egui_app::panes::VIEW_MENU;
use crate::state::{LayoutRequest, Panel};

type H = Harness<'static, ShellUi>;

fn tops(h: &H, label: &str) -> Vec<i32> {
    h.query_all_by_label(label).filter_map(|n| n.accesskit_node().bounding_box().map(|b| b.y0.round() as i32)).collect()
}

/// Open the View menu with a click on its button; the rows show a frame
/// or two later.
pub(super) fn open(h: &mut H) {
    h.get_by_role_and_label(Role::Button, VIEW_MENU).click();
    h.run_steps(3);
}

/// Click the row `label` of the View menu (a row is the node that is new
/// after the menu opened: the cards and the ribbon can have a twin).
pub(super) fn pick(h: &mut H, label: &str) {
    let before = tops(h, label);
    h.get_by_role_and_label(Role::Button, VIEW_MENU).click();
    let shows = |h: &H| tops(h, label).iter().any(|t| !before.contains(t));
    assert!(super::menu_acts::run_until(h, shows), "the View menu shows {label:?}");
    let node = h
        .query_all_by_label(label)
        .find(|n| n.accesskit_node().bounding_box().is_some_and(|b| !before.contains(&(b.y0.round() as i32))))
        .expect("the row");
    node.click();
    h.run_steps(4);
}

fn checked(h: &H, label: &str) -> bool {
    h.query_all_by_label(label).any(|n| n.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
}

/// The arrangement of a new window.
fn fresh() -> Vec<workspace::PaneSnapshot> {
    Workspace::default_layout().arrangement()
}

fn shell() -> H {
    let mut h = shell_harness();
    h.run_steps(3);
    h
}

/// The bar has File and View side by side; View stays with the ribbon
/// folded and with every card closed.
#[test]
fn the_bar_has_a_view_menu_beside_file_in_each_state() {
    let mut h = shell();
    let file = h.get_by_role_and_label(Role::Button, panes::FILE_MENU).rect();
    let view = h.get_by_role_and_label(Role::Button, VIEW_MENU).rect();
    assert!(file.right() <= view.left() && (file.center().y - view.center().y).abs() < 1.0, "View stands right of File: {file:?} {view:?}");
    pick(&mut h, panes::RIBBON);
    assert!(h.state().state.ribbon_view.folded, "the Ribbon row folds the ribbon");
    assert!(h.query_by_role_and_label(Role::Button, VIEW_MENU).is_some(), "View stays with the ribbon folded");
    for p in [Panel::Browser, Panel::Properties] {
        if h.state().state.panels_open.get(p) {
            h.state_mut().dock.apply(LayoutRequest::Toggle(p));
        }
    }
    h.run_steps(3);
    assert!(!h.state().state.panels_open.browser && !h.state().state.panels_open.properties, "every card is closed");
    assert!(h.query_by_role_and_label(Role::Button, VIEW_MENU).is_some(), "View stays with every card closed");
    pick(&mut h, "Browser");
    assert!(h.state().state.panels_open.browser, "the Browser comes back from View");
}

/// Each row of View runs its command; the checks show the state.
#[test]
fn each_row_of_the_view_menu_runs_its_command() {
    let mut h = shell();
    open(&mut h);
    for row in ["Browser", "Properties", "AI Chat", panes::RIBBON, "Operation graph", "Debug info"] {
        assert!(h.query_all_by_role_and_label(Role::CheckBox, row).count() > 0, "a check row {row:?}");
    }
    assert!(super::structural::painted(&h).iter().any(|(t, _)| t.eq_ignore_ascii_case("Debug")), "the group title is painted");
    assert!(h.query_by_label("Theme").is_none(), "no Theme row: it is in Settings");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    pick(&mut h, "AI Chat");
    assert!(h.state().state.panels_open.ai_chat, "AI Chat opens");
    pick(&mut h, "AI Chat");
    assert!(!h.state().state.panels_open.ai_chat, "and closes");
    pick(&mut h, "Debug info");
    assert!(h.state().state.debug_info_open, "Debug info opens");
    pick(&mut h, "Debug info");
    assert!(!h.state().state.debug_info_open, "and closes");
    pick(&mut h, panes::SAVE_SETUP);
    assert!(h.state().state.panel_setups_open, "Save current setup… opens its dialog");
}

/// A card that is closed can be opened from View, each one.
#[test]
fn each_closed_card_opens_from_the_view_menu() {
    for (label, p) in [("Browser", Panel::Browser), ("Properties", Panel::Properties), ("AI Chat", Panel::AiChat)] {
        let mut h = shell();
        if h.state().state.panels_open.get(p) {
            pick(&mut h, label);
        }
        assert!(!h.state().state.panels_open.get(p), "{label} is closed");
        pick(&mut h, label);
        assert!(h.state().state.panels_open.get(p), "{label} opens from View");
        assert!(h.state().dock.is_open(&panes_tab(p)), "{label} is in the workspace");
    }
}

fn panes_tab(p: Panel) -> Tab {
    match p {
        Panel::Browser => Tab::Browser,
        Panel::Properties => Tab::Properties,
        Panel::AiChat => Tab::AiChat,
        Panel::OperationGraph => Tab::OperationGraph,
    }
}

/// The Operation graph opens and closes from View with no visit to the
/// settings, and the check follows the card.
#[test]
fn the_debug_group_opens_the_operation_graph_with_no_setting() {
    let mut h = shell();
    assert!(!h.state().dock.is_open(&Tab::OperationGraph));
    pick(&mut h, "Operation graph");
    assert!(h.state().dock.is_open(&Tab::OperationGraph), "the card opens");
    open(&mut h);
    assert!(checked(&h, "Operation graph"), "the check follows the card");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    pick(&mut h, "Operation graph");
    assert!(!h.state().dock.is_open(&Tab::OperationGraph), "the same row closes it");
}

/// Close, float and fold cards, then View > Reset to default: the layout of a
/// new window, closed, moved, floating, folded and resized cards included.
#[test]
fn reset_layout_gives_the_layout_of_a_new_window() {
    let mut h = shell();
    let start = h.state().dock.arrangement();
    assert_eq!(start.len(), fresh().len(), "the seeded window starts as a new window");
    pick(&mut h, "AI Chat");
    pick(&mut h, "Debug info");
    let v = h.state().dock.rect_of(&Tab::Viewport).expect("view");
    h.state_mut().dock.float(Tab::DebugInfo, Some(egui::Rect::from_min_size(v.min + egui::vec2(40.0, 40.0), egui::vec2(300.0, 180.0))));
    h.state_mut().dock.set_width(&Tab::Browser, 420.0);
    h.state_mut().dock.split_pane(&Tab::Properties, workspace::Side::Below, 0.5, Tab::OperationGraph);
    h.run_steps(3);
    let fold = h.state().dock.chrome(&Tab::Browser, workspace::Chrome::Collapse).expect("the fold arrow");
    super::click_viewport(&mut h, fold.center());
    h.run_steps(4);
    assert!(h.state().dock.is_folded(&Tab::Browser), "the Browser is folded");
    assert_ne!(h.state().dock.arrangement(), start, "the layout was changed");
    pick(&mut h, "Reset to default");
    h.run_steps(4);
    assert_eq!(h.state().dock.arrangement(), fresh(), "the layout of a new window");
    assert!(h.state().dock.folds().is_empty() && h.state().dock.floats().is_empty());
    let (b, p) = (h.state().dock.rect_of(&Tab::Browser).expect("browser"), h.state().dock.rect_of(&Tab::Properties).expect("properties"));
    assert!((b.width() - 246.0).abs() < 2.0 && (p.width() - 296.0).abs() < 2.0, "default widths: {b:?} {p:?}");
    assert!(!h.state().state.debug_info_open && !h.state().state.panels_open.operation_graph);
    assert!(h.state().state.pending.is_empty(), "layout is no command");
}

/// With the ribbon open and folded, a click on View > Panel setups… opens
/// the window; with every card closed it still does; a saved setup loads.
#[test]
fn panel_setups_open_from_view_and_a_saved_setup_loads() {
    for folded in [false, true] {
        let mut h = shell();
        if folded {
            pick(&mut h, panes::RIBBON);
        }
        assert_eq!(h.state().state.ribbon_view.folded, folded);
        pick(&mut h, panes::SAVE_SETUP);
        assert!(h.state().state.panel_setups_open, "the window opens (ribbon folded: {folded})");
    }
    // Save under a name (the window opens from View), move the cards, load the
    // setup from its row in View, then Reset to default; delete it from View.
    let mut h = shell();
    open(&mut h);
    assert!(h.query_by_label("Mine").is_none(), "no saved setup: no row");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    pick(&mut h, panes::SAVE_SETUP);
    h.state_mut().state.setup_name_draft = "Mine".to_owned();
    h.run_steps(2);
    h.get_by_label("Save current setup").click();
    h.run_steps(4);
    assert!(h.state().state.panel_setups.setups.iter().any(|s| s.name == "Mine"), "the setup is saved");
    let saved = h.state().dock.arrangement();
    h.state_mut().state.panel_setups_open = false;
    h.run_steps(2);
    pick(&mut h, "Properties");
    pick(&mut h, "AI Chat");
    assert_ne!(h.state().dock.arrangement(), saved);
    pick(&mut h, "Mine");
    assert_eq!(h.state().dock.arrangement(), saved, "the saved setup is back, loaded from View");
    pick(&mut h, "Properties");
    pick(&mut h, panes::RESET);
    assert_eq!(h.state().dock.arrangement(), fresh(), "Reset to default gives the layout of a new window");
    // The switch of the automatic load and the delete submenu are in View too.
    let auto = h.state().state.panel_setups.auto_load;
    pick(&mut h, panes::AUTO_LOAD);
    assert_ne!(h.state().state.panel_setups.auto_load, auto, "the switch flips");
    open(&mut h);
    h.get_by_label(panes::DELETE_SETUP).click();
    h.run_steps(3);
    assert!(tops(&h, "Mine").len() >= 2, "the submenu lists the setup beside its load row");
    h.query_all_by_label("Mine").last().expect("the delete row").click();
    h.run_steps(4);
    assert!(h.state().state.panel_setups.setups.iter().all(|s| s.name != "Mine"), "the setup is deleted from View");
}

/// 1366 x 768 with a long project name: File, View, the tab and the search
/// do not overlap.
#[test]
fn a_long_project_name_overlaps_nothing_in_the_bar() {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(1366.0, 768.0));
    h.state_mut().state.project_path = Some(std::path::PathBuf::from(format!("{}.camproj", "a-very-long-project-name-".repeat(6))));
    h.run_steps(4);
    let file = h.get_by_role_and_label(Role::Button, panes::FILE_MENU).rect();
    let view = h.get_by_role_and_label(Role::Button, VIEW_MENU).rect();
    let tab = h.get_by_role_and_label(Role::Tab, &panes::document_name(&h.state().state)).rect();
    let search = h.query_all_by_label(panes::SEARCH_NAME).map(|n| n.rect()).next().expect("the search field");
    let row = [("File", file), ("View", view), ("tab", tab), ("search", search)];
    for (i, (a, ra)) in row.iter().enumerate() {
        for (b, rb) in &row[i + 1..] {
            assert!(!ra.intersects(*rb), "{a} {ra:?} overlaps {b} {rb:?}");
        }
    }
}

/// A long list of saved setups in a short window: the last name and Reset to default can both
/// be reached (the kit menu scrolls), and a click on the last name loads that setup.
#[test]
fn forty_saved_setups_in_a_short_window_scroll_to_the_last_name_and_to_reset() {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 480.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    for i in 1..=40 {
        h.state_mut().state.panel_setup_ask = Some(crate::state::PanelSetupAsk::Save(format!("S{i:02}")));
        h.run_steps(1);
    }
    assert_eq!(h.state().state.panel_setups.setups.len(), 40);
    open(&mut h);
    let inside = |h: &H, label: &str| {
        h.query_all_by_label(label)
            .filter_map(|n| n.accesskit_node().bounding_box())
            .any(|b| b.y0 >= 0.0 && b.y1 <= 480.0)
    };
    for label in ["S40", panes::RESET] {
        let node = h.query_all_by_label(label).find(|n| n.accesskit_node().bounding_box().is_some()).unwrap_or_else(|| panic!("a row {label:?}"));
        node.scroll_to_me();
        h.run_steps(4);
        assert!(inside(&h, label), "{label:?} can be scrolled into the window of 480 points");
    }
    let last = h.query_all_by_label("S40").find(|n| n.accesskit_node().bounding_box().is_some_and(|b| b.y1 <= 480.0)).expect("the last name in view");
    last.click();
    h.run_steps(3);
    assert_eq!(h.state().state.panel_setups.last.as_deref(), Some("S40"), "a click on the last name loads it");
}
