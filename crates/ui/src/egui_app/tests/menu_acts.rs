//! #5959: each kind of kit menu row of the app bar runs what the old row
//! ran - Help > Tips and Keyboard shortcuts, the kit Help button's User
//! guide, View > Panels > Panel setups… and Reset layout, a Theme row in
//! force, the More menu's Home row - and the pointer on
//! another bar title opens that menu while one is open.
//! Gate map: covers ui::egui_app::panes (menu_rows, menu_bar, app_bar,
//! app_bar_row).
//! Provenance: our own tests over our own menus; no vendor material.

use egui::accesskit::Role;

use super::*;

type H = Harness<'static, ShellUi>;

/// The most frames a kit menu or flyout takes to show its rows (it
/// measures for one frame first).
const MAX_FRAMES: usize = 12;

/// Run frames until `done` holds, at most `MAX_FRAMES`. Gives whether it held.
pub(super) fn run_until(h: &mut H, done: impl Fn(&H) -> bool) -> bool {
    for _ in 0..MAX_FRAMES {
        if done(h) {
            return true;
        }
        h.step();
    }
    done(h)
}

/// The tops of the nodes of `role` and `label`: a menu row is the one that
/// is new after its menu opened (the ribbon can have a twin).
fn tops(h: &H, role: Role, label: &str) -> Vec<i32> {
    h.query_all_by_role_and_label(role, label).map(|n| n.rect().top().round() as i32).collect()
}

/// Click the node of `role` and `label` that is not in `before`, once it shows.
fn pick_new(h: &mut H, role: Role, label: &str, before: &[i32]) {
    let shows = |h: &H| tops(h, role, label).iter().any(|t| !before.contains(t));
    assert!(run_until(h, shows), "the menu row {label:?} shows");
    let node = h
        .query_all_by_role_and_label(role, label)
        .find(|n| !before.contains(&(n.rect().top().round() as i32)))
        .unwrap_or_else(|| panic!("the menu row {label:?}"));
    node.click();
}

/// Open the bar menu `title`, then click its row `row` (through the
/// flyout `via`, when it is in one).
pub(super) fn pick(h: &mut H, title: &str, via: Option<&str>, row: &str) {
    menus_on(h);
    let before_via = via.map(|v| tops(h, Role::Button, v)).unwrap_or_default();
    let before = tops(h, Role::Button, row);
    h.get_by_role_and_label(Role::Button, &format!("{title} menu")).click();
    if let Some(v) = via {
        pick_new(h, Role::Button, v, &before_via);
    }
    pick_new(h, Role::Button, row, &before);
}

/// Click the node `label` that is not a button of the ribbon: the names of
/// the operation kinds are always in the row, also while a list shows them.
pub(super) fn click_off_ribbon(h: &mut H, label: &str) {
    let row: Vec<egui::Rect> = super::ribbon_kit_row::drawn(h).cells.iter().map(|c| c.rect).collect();
    let in_row = |r: egui::Rect| row.iter().any(|c| (c.min - r.min).length() < 0.5 && (c.width() - r.width()).abs() < 0.5);
    let shows = |h: &H| h.query_all_by_label(label).any(|n| !in_row(n.rect()));
    assert!(run_until(h, shows), "{label:?} shows outside the ribbon");
    if let Some(n) = h.query_all_by_label(label).find(|n| !in_row(n.rect())) {
        n.click();
    }
}

/// Open the flyout `via` of the bar menu `title`, and wait for its row `row`
/// of `role`.
pub(super) fn open_flyout(h: &mut H, title: &str, via: &str, (role, row): (Role, &str)) {
    menus_on(h);
    let before = tops(h, Role::Button, via);
    h.get_by_role_and_label(Role::Button, &format!("{title} menu")).click();
    pick_new(h, Role::Button, via, &before);
    assert!(run_until(h, |h| h.query_by_role_and_label(role, row).is_some()), "{title} > {via} shows {row:?}");
}

/// Click the check row `row` of View > Panels, as the user does.
pub(super) fn pick_panel(h: &mut H, row: &str) {
    open_flyout(h, "View", "Panels", (Role::CheckBox, row));
    h.get_by_role_and_label(Role::CheckBox, row).click();
    h.run_steps(3);
}

#[test]
fn help_menu_rows_open_tips_and_the_shortcuts_window() {
    let mut h = menu_harness();
    h.run();
    pick(&mut h, "Help", None, "Tips");
    assert!(run_until(&mut h, |h| h.state().state.tips_open), "Help > Tips opens the Tips window");
    h.state_mut().state.tips_open = false;
    h.run();
    pick(&mut h, "Help", None, "Keyboard shortcuts");
    assert!(run_until(&mut h, |h| h.state().state.shortcuts_open), "Help > Keyboard shortcuts opens its window");
    h.state_mut().state.shortcuts_open = false;
    h.run();
    // Flow slice 21: the version, the build time and the commit are here.
    pick(&mut h, "Help", None, panes::ABOUT);
    assert!(run_until(&mut h, |h| h.query_by_label("Source commit").is_some()), "Help > About CamCraft opens the About page");
}

/// The kit Help button's User guide row opens the guide; in the browser
/// build the link is the page's own new tab, so the test reads it.
#[test]
fn the_help_button_user_guide_row_opens_the_guide() {
    let mut h = menu_harness();
    h.state_mut().state.browser_build = true;
    h.run();
    let before = tops(&h, Role::Button, "User guide");
    h.get_by_role_and_label(Role::Button, panes::HELP).click();
    pick_new(&mut h, Role::Button, "User guide", &before);
    let opened = |h: &H| {
        h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::OpenUrl(open) if open.url == panes::HELP_URL))
    };
    assert!(run_until(&mut h, opened), "Help > User guide opens {}", panes::HELP_URL);
}

#[test]
fn view_panels_rows_open_panel_setups_and_reset_the_layout() {
    let mut h = menu_harness();
    h.run();
    pick(&mut h, "View", Some("Panels"), "Panel setups\u{2026}");
    assert!(run_until(&mut h, |h| h.state().state.panel_setups_open), "View > Panels > Panel setups… opens the window");
    h.state_mut().state.panel_setups_open = false;
    // Reset layout files the reset request: the AI Chat pane,
    // closed by default, stays closed after a reset.
    h.state_mut().state.layout_request = Some(crate::state::LayoutRequest::Toggle(crate::state::Panel::AiChat));
    assert!(run_until(&mut h, |h| h.state().state.panels_open.get(crate::state::Panel::AiChat)), "the AI Chat pane opens");
    pick(&mut h, "View", Some("Panels"), "Reset layout");
    assert!(
        run_until(&mut h, |h| !h.state().state.panels_open.get(crate::state::Panel::AiChat)),
        "View > Panels > Reset layout restores the default panes"
    );
}

/// A pick of the theme in force changes nothing.
#[test]
fn a_pick_of_the_theme_in_force_queues_nothing() {
    let mut h = menu_harness();
    h.run();
    let theme = camcraft_app::commands::theme_of(&h.state().state.session_prefs);
    let done = h.state().state.history.done_len();
    let before = tops(&h, Role::CheckBox, "Dark");
    h.get_by_role_and_label(Role::Button, "View menu").click();
    let flyout = tops(&h, Role::Button, "Theme");
    pick_new(&mut h, Role::Button, "Theme", &flyout);
    pick_new(&mut h, Role::CheckBox, "Dark", &before);
    h.run_steps(3);
    assert_eq!(camcraft_app::commands::theme_of(&h.state().state.session_prefs), theme, "the theme stays");
    assert_eq!(h.state().state.history.done_len(), done, "no command ran");
}

/// At 420 px Home is behind More: its Home row opens the Home page.
#[test]
fn the_more_menu_home_row_opens_the_home_page() {
    let mut h = menu_harness();
    h.set_size(egui::Vec2::new(420.0, 768.0));
    h.run_steps(4);
    assert!(!crate::egui_app::home::is_open(&mut h.state_mut().state), "Home is closed at the start");
    let before = tops(&h, Role::Button, crate::egui_app::home::HOME);
    h.get_by_role_and_label(Role::Button, panes::MORE).click();
    pick_new(&mut h, Role::Button, crate::egui_app::home::HOME, &before);
    assert!(run_until(&mut h, |h| h.state().state.home_page.is_some()), "More > Home opens the Home page");
}

/// While one bar menu is open, the pointer on another title opens that
/// menu and closes the first.
#[test]
fn the_pointer_on_another_title_switches_the_open_menu() {
    let mut h = menu_harness();
    h.run();
    let paste = tops(&h, Role::Button, "Paste");
    let panels = tops(&h, Role::Button, "Panels");
    h.get_by_role_and_label(Role::Button, "Edit menu").click();
    let edit_open = |h: &H| tops(h, Role::Button, "Paste").iter().any(|t| !paste.contains(t));
    assert!(run_until(&mut h, edit_open), "Edit opens");
    h.get_by_role_and_label(Role::Button, "View menu").hover();
    let view_open = |h: &H| tops(h, Role::Button, "Panels").iter().any(|t| !panels.contains(t));
    assert!(run_until(&mut h, view_open), "the pointer on View opens View");
    assert!(!edit_open(&h), "and Edit closes");
}
