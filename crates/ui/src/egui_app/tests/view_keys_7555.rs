//! #7555: the keys that other CAD programs share - redo on Ctrl+Shift+Z,
//! Backspace delete, End fit, Home, Ctrl+1..7 views, Ctrl+A and an Escape
//! that clears the selection. Each key is a real key event sent to the shell;
//! a focused text field keeps Backspace, Ctrl+A and Escape.
//! Gate map: covers ui::egui_app::panes::table, ui::egui_app::panes::view_keys, ui::egui_app::shell.
//! Provenance: our own tests over our own shell; no vendor material.

use super::*;
use crate::egui_app::viewport_bar::Nav;
use crate::state::Sim;
use crate::viewport::Camera;

/// Send one key with its modifiers, as the shell receives it, and settle.
fn press(h: &mut Harness<'static, ShellUi>, key: Key, mods: Modifiers) {
    h.input_mut().events.push(Event::ModifiersChanged(mods));
    h.input_mut().events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods });
    h.run_steps(3);
    h.input_mut().events.push(Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: mods });
    h.input_mut().events.push(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
}

fn has_block(h: &Harness<'static, ShellUi>) -> bool {
    model::find_by_name(&h.state().state.world, "Block").is_some()
}

/// The seeded shell with the Block selected by a viewport click.
fn block_selected() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.run();
    let c = vp_center(h.state());
    click_viewport(&mut h, c);
    assert_eq!(h.state().state.status, "selected Block");
    h.state_mut().state.history.mark_clean();
    h
}

fn open_search(h: &mut Harness<'static, ShellUi>) {
    h.state_mut().state.ribbon_view.open_search();
    h.run_steps(3);
}

#[test]
fn ctrl_shift_z_redoes_and_ctrl_y_still_does() {
    let mut h = block_selected();
    press(&mut h, Key::Delete, Modifiers::NONE);
    assert!(!has_block(&h), "Delete removes the Block");
    press(&mut h, Key::Z, Modifiers::COMMAND);
    assert!(has_block(&h), "Ctrl+Z brings it back");
    press(&mut h, Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(!has_block(&h), "Ctrl+Shift+Z redoes the delete");
    press(&mut h, Key::Z, Modifiers::COMMAND);
    press(&mut h, Key::Y, Modifiers::COMMAND);
    assert!(!has_block(&h), "Ctrl+Y still redoes");
}

#[test]
fn backspace_deletes_the_selection_and_undo_brings_it_back() {
    let mut h = block_selected();
    press(&mut h, Key::Backspace, Modifiers::NONE);
    assert!(!has_block(&h), "Backspace deletes the selected model");
    press(&mut h, Key::Z, Modifiers::COMMAND);
    assert!(has_block(&h), "one Undo after Backspace brings the model back");
}

#[test]
fn a_focused_field_keeps_backspace_ctrl_a_and_escape() {
    let mut h = block_selected();
    open_search(&mut h);
    h.state_mut().state.ribbon_view.search = "pock".to_owned();
    h.run_steps(2);
    assert!(h.state().state.has_selection(), "opening the search keeps the selection");
    assert!(h.ctx.memory(|m| m.focused().is_some()), "the search field has focus");
    press(&mut h, Key::Backspace, Modifiers::NONE);
    assert!(has_block(&h), "Backspace in a text field does not delete the model");
    press(&mut h, Key::A, Modifiers::COMMAND);
    assert!(h.state().state.pending.is_empty(), "Ctrl+A in a text field queues nothing");
    assert!(h.state().state.has_selection(), "Backspace and Ctrl+A keep the selection");
    assert!(h.ctx.memory(|m| m.focused().is_some()), "the field still has focus before Escape");
    press(&mut h, Key::Escape, Modifiers::NONE);
    assert!(!h.state().state.ribbon_view.search_open, "Escape closes the search first");
    assert!(h.state().state.has_selection(), "the same Escape does not clear the selection");
}

fn cam_of(h: &Harness<'static, ShellUi>) -> Camera {
    h.state().state.cam
}

#[test]
fn end_and_f_fit_the_view() {
    for key in [Key::End, Key::F] {
        let mut h = shell_harness();
        h.run();
        let fitted = cam_of(&h);
        h.state_mut().state.cam.dist = fitted.dist * 4.0;
        h.run_steps(2);
        press(&mut h, key, Modifiers::NONE);
        assert!((cam_of(&h).dist - fitted.dist).abs() < 1e-6, "{key:?} fits the document again");
    }
}

#[test]
fn home_goes_isometric_then_fits_and_is_one_action() {
    let mut h = shell_harness();
    h.run();
    let fitted = cam_of(&h);
    let st = &mut h.state_mut().state;
    st.cam = st.cam.oriented(0.0, 0.0);
    st.cam.dist = fitted.dist * 4.0;
    h.run_steps(2);
    press(&mut h, Key::Home, Modifiers::NONE);
    let now = cam_of(&h);
    assert_eq!((now.yaw, now.pitch), (-0.9, 0.5), "Home looks from the isometric side");
    assert!((now.dist - fitted.dist).abs() < 1e-6, "Home then fits the document");
    // The menu row runs the same action.
    let row = panes::TABLE.iter().find(|r| r.id == "view.home").expect("the home-view row");
    assert_eq!(row.cmd, Cmd::Home);
    assert_eq!(panes::key_hints(Cmd::Home).as_deref(), Some("Home"));
}

#[test]
fn a_middle_double_click_in_the_view_goes_home() {
    let mut h = shell_harness();
    h.run();
    let fitted = cam_of(&h);
    h.state_mut().state.cam = fitted.oriented(0.2, 0.1);
    h.state_mut().state.cam.dist = fitted.dist * 3.0;
    h.run_steps(2);
    let c = vp_center(h.state());
    set_pos(&mut h, c);
    // Both clicks in one frame: the harness' step time must not decide a double-click.
    for pressed in [true, false, true, false] {
        h.input_mut().events.push(Event::PointerButton { pos: c, button: egui::PointerButton::Middle, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(3);
    let now = cam_of(&h);
    assert_eq!((now.yaw, now.pitch), (-0.9, 0.5), "a middle double-click goes to the home view");
    assert!((now.dist - fitted.dist).abs() < 1e-6, "and fits the document");
}

#[test]
fn ctrl_1_to_7_set_the_standard_views_in_order() {
    let views = [Nav::Front, Nav::Back, Nav::Left, Nav::Right, Nav::Top, Nav::Bottom, Nav::Iso];
    let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7];
    let mut seen: Vec<(f64, f64)> = Vec::new();
    for (key, view) in keys.into_iter().zip(views) {
        let start = Camera::default().oriented(2.5, -0.3);
        let mut want = shell_harness();
        want.run();
        want.state_mut().state.cam = start;
        viewport_bar::act(&mut want.state_mut().state, view);
        want.run_steps(2);
        let mut h = shell_harness();
        h.run();
        h.state_mut().state.cam = start;
        press(&mut h, key, Modifiers::COMMAND);
        let (got, exp) = (cam_of(&h), cam_of(&want));
        assert_eq!((got.yaw, got.pitch), (exp.yaw, exp.pitch), "Ctrl+{key:?} sets {view:?}");
        assert!(!seen.contains(&(got.yaw, got.pitch)), "each view is its own");
        seen.push((got.yaw, got.pitch));
    }
}

#[test]
fn view_keys_while_a_dialog_is_open_move_the_camera_only() {
    let mut h = shell_harness();
    h.run();
    h.state_mut().state.unsaved_prompt = Some(CommandKind::NewDocument);
    h.run_steps(3);
    let top = h.state().state.history.top_id();
    press(&mut h, Key::Num5, Modifiers::COMMAND);
    assert!(h.state().state.unsaved_prompt.is_some(), "the dialog stays open");
    assert_eq!(h.state().state.history.top_id(), top, "a view key changes no document");
}

#[test]
fn home_while_a_simulation_plays_moves_the_camera_and_not_the_playhead() {
    let mut h = shell_harness();
    h.run();
    h.state_mut().state.sim = Some(Sim::new());
    h.run_steps(2);
    let top = h.state().state.history.top_id();
    press(&mut h, Key::Home, Modifiers::NONE);
    assert!(h.state().state.sim.is_some(), "the simulation stays armed");
    assert_eq!(h.state().state.history.top_id(), top);
    assert_eq!(cam_of(&h).yaw, -0.9, "Home still goes to the home view");
}

#[test]
fn escape_clears_the_selection_when_nothing_else_wants_it() {
    let mut h = block_selected();
    press(&mut h, Key::Escape, Modifiers::NONE);
    assert!(!h.state().state.has_selection(), "an unclaimed Escape clears the selection");
    assert!(has_block(&h), "the model stays");
    let top = h.state().state.history.top_id();
    press(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(h.state().state.history.top_id(), top, "Escape with nothing selected does nothing");
}

#[test]
fn escape_keeps_its_owners_first() {
    // Measure armed: Escape closes it and keeps the selection.
    let mut h = block_selected();
    crate::measure_pick::toggle(&mut h.state_mut().state);
    h.run_steps(2);
    press(&mut h, Key::Escape, Modifiers::NONE);
    assert!(!crate::measure_pick::collecting(&h.state().state), "Escape closes Measure");
    assert!(h.state().state.has_selection(), "the selection stays for that press");
    // The unsaved-changes prompt: Escape closes the prompt only.
    h.state_mut().state.unsaved_prompt = Some(CommandKind::NewDocument);
    h.run_steps(3);
    press(&mut h, Key::Escape, Modifiers::NONE);
    assert!(h.state().state.unsaved_prompt.is_none(), "Escape closes the prompt");
    assert!(h.state().state.has_selection(), "the selection stays for that press");
    // A Display menu that is open takes the key too.
    h.state_mut().state.display_menu_open = true;
    h.run_steps(3);
    press(&mut h, Key::Escape, Modifiers::NONE);
    assert!(h.state().state.has_selection(), "an open menu keeps the selection");
    // Nothing else is open now: the next press clears it.
    h.state_mut().state.display_menu_open = false;
    h.run_steps(3);
    press(&mut h, Key::Escape, Modifiers::NONE);
    assert!(!h.state().state.has_selection());
}

#[test]
fn every_key_of_the_menus_is_shown() {
    for (cmd, want) in [
        // The row is compact: one key, the platform's own.
        (Cmd::Redo, crate::shortcut_keys::chord(if cfg!(target_os = "macos") { "Shift+Z" } else { "Y" })),
        (Cmd::Delete, "Del, Backspace".to_owned()),
        (Cmd::Frame, "F, End".to_owned()),
        (Cmd::Nav(Nav::Front), crate::shortcut_keys::chord("1")),
        (Cmd::Nav(Nav::Iso), crate::shortcut_keys::chord("7")),
        (Cmd::SelectAll, crate::shortcut_keys::chord("A")),
    ] {
        assert_eq!(panes::key_hints(cmd), Some(want), "{cmd:?}");
    }
}
