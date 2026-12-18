//! #7556: the view-change easing rows of the Graphics section (a switch and a speed, kept in
//! `view.json`), and the compass buttons that this issue wires: turn around and Home.
//!
//! Provenance: our own tests over our own window.
//! Gate map: covers ui::egui_app::settings_graphics, ui::egui_app::viewport_hud, ui::view_anim.

use camcraft_app::view::ViewAnimSpeed;

use super::*;

#[test]
fn the_switch_and_the_speed_are_rows_that_keep_their_choice() {
    let file = temp_file("anim");
    let _scratch = Scratch(file.clone());
    let mut h = open_graphics(&file);
    for label in [rows::ANIMATE_VIEWS, rows::ANIM_SPEED, "Slow", "Normal", "Fast"] {
        assert!(h.query_by_label(label).is_some(), "row {label:?}");
    }
    assert!(h.state().state.view_anim.on, "the default is on, as in SolidCraft");
    press(&mut h, "Fast");
    assert_eq!(h.state().state.view_anim.speed, ViewAnimSpeed::Fast);
    press(&mut h, rows::ANIMATE_VIEWS);
    assert!(!h.state().state.view_anim.on, "the switch turns it off");
    assert!(h.state().state.pending.is_empty(), "a view setting is never a command");
    super::super::settings_window::apply(&mut h);
    let (prefs, note) = view::load(&file);
    assert_eq!((prefs.animate_views, prefs.view_anim_speed, note), (false, ViewAnimSpeed::Fast, None));
}

#[test]
fn the_page_defaults_turn_it_on_at_normal_speed() {
    let file = temp_file("anim-default");
    let _scratch = Scratch(file.clone());
    let mut h = open_graphics(&file);
    h.state_mut().state.set_view_anim(false, ViewAnimSpeed::Slow);
    crate::egui_app::settings_graphics::defaults(&mut h.state_mut().state);
    let a = &h.state().state.view_anim;
    assert_eq!((a.on, a.speed), (true, ViewAnimSpeed::Normal));
}

#[test]
fn cancel_puts_the_animation_setting_back() {
    let file = temp_file("anim-cancel");
    let _scratch = Scratch(file.clone());
    let mut h = open_graphics(&file);
    press(&mut h, rows::ANIMATE_VIEWS);
    assert!(!h.state().state.view_anim.on);
    press(&mut h, crate::egui_app::settings_window::CANCEL);
    assert!(h.state().state.view_anim.on, "Cancel takes back what the window changed");
}

#[test]
fn the_compass_turn_around_button_turns_the_view_half_a_turn() {
    let mut h = shell_harness();
    h.run();
    h.state_mut().state.cam.yaw = 0.5;
    let c = hud(h.state()).centre();
    click_viewport(&mut h, c + egui::vec2(37.0, -37.0));
    let yaw = h.state().state.cam.yaw;
    assert!((yaw - (0.5 - std::f64::consts::PI)).abs() < 1e-9, "a half turn: {yaw}");
}

#[test]
fn the_compass_home_chip_goes_to_the_isometric_home_view_and_fits() {
    let mut h = shell_harness();
    h.run();
    h.state_mut().state.cam.yaw = 0.5;
    h.state_mut().state.cam.dist = 999.0;
    let c = hud(h.state()).centre();
    click_viewport(&mut h, c + egui::vec2(-37.0, -37.0));
    let cam = h.state().state.cam;
    assert_eq!((cam.yaw, cam.pitch), (crate::view_frame::ISO_YAW, crate::view_frame::ISO_PITCH));
    assert!(cam.dist < 999.0, "and the model is fitted");
}
