//! Flow slice 30a, the keyboard set (flow-v1 design step 13, #7555): the
//! second keys of Redo (Cmd/Ctrl+Shift+Z) and Delete (Backspace), and the
//! Browser's operation keys F2, Cmd/Ctrl+D, Alt+Up and Alt+Down. Each key runs
//! its menu item's command (one undo step), and none of the new ones fires
//! while a text field has the keys or a window is open.
//! Gate map: covers ui::egui_app::panes, ui::egui_app::tree_menu.
//! Provenance: our own tests over our own key table; no HSMWorks material
//! involved.

use egui::accesskit::Role;

use super::*;

type H = Harness<'static, ShellUi>;

const OP: &str = "Contour1";

fn select(h: &mut H, name: &str) {
    h.state_mut().state.pending.push_back(CommandKind::Select(Some(name.into())));
    h.run_steps(2);
}

/// The seeded shell with its operation selected.
fn ready() -> H {
    let mut h = shell_harness();
    select(&mut h, OP);
    assert_eq!(h.state().state.selected_operation().as_deref(), Some(OP));
    h
}

fn press(h: &mut H, mods: Modifiers, key: Key) {
    h.key_press_modifiers(mods, key);
    h.run_steps(3);
}

fn ops(h: &H) -> Vec<String> {
    let world = &h.state().state.world;
    camcraft_app::program_entry::sequence(world).into_iter().map(|(n, _)| n).collect()
}

fn exists(h: &H, name: &str) -> bool {
    model::find_by_name(&h.state().state.world, name).is_some()
}

/// A text field (the command search) has the keys.
fn typing(h: &mut H) {
    h.get_by_role_and_label(Role::TextInput, panes::SEARCH_NAME).click();
    h.run_steps(2);
    assert!(h.ctx.memory(|m| m.focused().is_some()), "the search field has the keys");
}

/// The Machines window (a kit window) stands open.
fn window(h: &mut H) {
    let setup = camcraft_app::setup::active(&h.state().state.world).unwrap_or_default();
    h.state_mut().state.open_machines_window(&setup);
    h.run_steps(3);
}

#[test]
fn backspace_deletes_the_selection_as_del_does() {
    let mut h = ready();
    press(&mut h, Modifiers::NONE, Key::Backspace);
    assert!(!exists(&h, OP), "Backspace deleted the selected operation");
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(exists(&h, OP), "one undo step brings it back");

    let mut h = ready();
    typing(&mut h);
    press(&mut h, Modifiers::NONE, Key::Backspace);
    assert!(exists(&h, OP), "Backspace in a text field deletes no operation");
}

#[test]
fn shift_z_redoes_as_y_does() {
    let mut h = ready();
    press(&mut h, Modifiers::NONE, Key::Delete);
    assert!(!exists(&h, OP));
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(exists(&h, OP), "Cmd/Ctrl+Z undoes");
    press(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert!(!exists(&h, OP), "Cmd/Ctrl+Shift+Z redoes the delete");
}

#[test]
fn command_d_duplicates_the_selected_operation() {
    let mut h = ready();
    let before = ops(&h);
    press(&mut h, Modifiers::COMMAND, Key::D);
    assert_eq!(ops(&h).len(), before.len() + 1, "one copy: {:?}", ops(&h));
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(ops(&h), before, "the copy is one undo step");

    let mut h = ready();
    typing(&mut h);
    press(&mut h, Modifiers::COMMAND, Key::D);
    assert_eq!(ops(&h), before, "no copy while a field has the keys");

    let mut h = ready();
    window(&mut h);
    press(&mut h, Modifiers::COMMAND, Key::D);
    assert_eq!(ops(&h), before, "no copy while a window is open");
}

#[test]
fn alt_arrows_move_the_selected_operation() {
    let mut h = ready();
    press(&mut h, Modifiers::COMMAND, Key::D);
    let two = ops(&h);
    assert_eq!(two.first().map(String::as_str), Some(OP), "{two:?}");
    select(&mut h, OP);
    press(&mut h, Modifiers::ALT, Key::ArrowDown);
    assert_eq!(ops(&h).get(1).map(String::as_str), Some(OP), "Alt+Down moved it down: {:?}", ops(&h));
    press(&mut h, Modifiers::ALT, Key::ArrowUp);
    assert_eq!(ops(&h), two, "Alt+Up moved it back");
    press(&mut h, Modifiers::ALT, Key::ArrowDown);
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(ops(&h), two, "a move is one undo step");

    typing(&mut h);
    press(&mut h, Modifiers::ALT, Key::ArrowDown);
    assert_eq!(ops(&h), two, "no move while a field has the keys");
}

#[test]
fn f2_renames_the_selected_operation() {
    let mut h = ready();
    h.state_mut().state.rename_draft = None;
    press(&mut h, Modifiers::NONE, Key::F2);
    let draft = h.state().state.rename_draft.as_ref().map(|(key, _)| key.clone());
    assert_eq!(draft.as_deref(), Some(OP), "F2 starts the rename, as the menu's Rename does");
    assert_eq!(h.state().state.pane_target(), UiTarget::Operation(OP.into()));

    let mut h = ready();
    h.state_mut().state.rename_draft = None;
    typing(&mut h);
    press(&mut h, Modifiers::NONE, Key::F2);
    assert!(h.state().state.rename_draft.is_none(), "no rename while a field has the keys");
}

/// The row menu writes the keys that work on the selected row.
#[test]
fn the_row_menu_shows_the_new_keys() {
    let h = ready();
    let items = crate::egui_app::tree_menu::op_items(&h.state().state, OP);
    let key = |label: &str| items.iter().find(|i| i.label == label).map(|i| i.shortcut.clone());
    let alt = if cfg!(target_os = "macos") { "Option" } else { "Alt" };
    assert_eq!(key("Rename").as_deref(), Some("F2"));
    assert_eq!(key("Duplicate"), Some(crate::shortcut_keys::chord("D")));
    assert_eq!(key("Move up"), Some(format!("{alt}+Up")));
    assert_eq!(key("Move down"), Some(format!("{alt}+Down")));
    assert_eq!(key("Edit").as_deref(), Some("Enter"));
}
