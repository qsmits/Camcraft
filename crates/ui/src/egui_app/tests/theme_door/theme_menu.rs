//! #5957: View > Theme on the kit's menu popup: Escape closes it, Home and End move to the first
//! and the last row, Enter picks. The list has no type-ahead (the kit's
//! menu has none).
//! Provenance: our own tests over our own shell; no vendor material.

use super::*;
use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::schema::ThemeRef;
use camcraft_app::schema::ColorVision;
use egui::accesskit::Role;

fn open_list(h: &mut Harness<'static, ShellUi>) {
    h.run();
    open_theme(h, "Tritanopia");
}

#[test]
fn escape_closes_the_list_and_changes_nothing() {
    let mut h = shell_harness();
    open_list(&mut h);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!theme_open(&h), "Escape closes the list");
    assert_eq!(color_vision_of(&h.state().state.session_prefs), ColorVision::Off);
}

#[test]
fn end_and_enter_pick_the_last_row() {
    let mut h = shell_harness();
    open_list(&mut h);
    h.key_press(egui::Key::End);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(!theme_open(&h), "a pick closes the list");
    assert_eq!(color_vision_of(&h.state().state.session_prefs), ColorVision::Tritan, "End then Enter picks the last mode");
}

#[test]
fn home_and_enter_pick_the_first_row_and_keep_the_current_theme() {
    let mut h = shell_harness();
    open_list(&mut h);
    h.key_press(egui::Key::Home);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(!theme_open(&h), "the current theme's row is a choice too: it closes the list");
    assert_eq!(theme_of(&h.state().state.session_prefs), ThemeRef::Dark);
}

#[test]
fn arrow_up_from_the_last_row_picks_the_one_before() {
    let mut h = shell_harness();
    open_list(&mut h);
    h.key_press(egui::Key::End);
    h.run_steps(2);
    h.key_press(egui::Key::ArrowUp);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(color_vision_of(&h.state().state.session_prefs), ColorVision::Deutan, "ArrowUp moves up one row from the last");
}

#[test]
fn pressing_the_view_title_with_the_list_open_closes_it() {
    let mut h = shell_harness();
    open_list(&mut h);
    h.get_by_role_and_label(Role::Button, "View menu").click();
    h.run_steps(4);
    assert!(!theme_open(&h), "the second press closes the menu; it does not open it twice");
}

#[test]
fn a_press_outside_the_list_closes_it() {
    let mut h = shell_harness();
    open_list(&mut h);
    let outside = egui::pos2(640.0, 600.0);
    super::super::set_pos(&mut h, outside);
    super::super::button_at(&mut h, egui::PointerButton::Primary, outside, true);
    super::super::button_at(&mut h, egui::PointerButton::Primary, outside, false);
    h.run_steps(3);
    assert!(!theme_open(&h), "an outside press closes the list");
}
