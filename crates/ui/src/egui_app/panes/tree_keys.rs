//! The operation keys of the Browser (flow slice 30a, flow-v1 design step 13):
//! F2 renames the selected operation, Cmd/Ctrl+D duplicates it, Alt+Up and
//! Alt+Down move it in its setup's program. Each key runs the row menu's own
//! item (`tree_menu::act`), so undo and MCP see the same command as a click on
//! the menu. No key fires while a widget has the keyboard, a kit window is
//! open, or a menu or popup is up. They run before the panes draw, so the
//! kit Browser's own arrow and F2 keys never see the same press.
//! Provenance: our own design notes (desktop tree convention); no vendor
//! material consulted.

use egui::{InputState, Key, Ui};

use crate::state::{State, TreeMenuTarget};

use super::table::Shortcut;
use crate::egui_app::{kit_window, tree_menu};

/// What a key does to the selected operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::egui_app) enum TreeKey {
    Rename,
    Duplicate,
    Up,
    Down,
}

/// The alternate key's name: Option on macOS, Alt elsewhere.
const fn alt(mac: &'static str, other: &'static str) -> &'static str {
    if cfg!(target_os = "macos") { mac } else { other }
}

const fn key(key: Key, command: bool, alt_on: bool, text: &'static str) -> Shortcut {
    Shortcut { key, command: Some(command), shift: Some(false), alt: Some(alt_on), typing: false, text }
}

/// The keys, one for each verb. The row menu shows their hints (`hint`).
pub(in crate::egui_app) const KEYS: [(TreeKey, Shortcut); 4] = [
    (TreeKey::Rename, key(Key::F2, false, false, "F2")),
    (TreeKey::Duplicate, key(Key::D, true, false, "D")),
    (TreeKey::Up, key(Key::ArrowUp, false, true, alt("Option+Up", "Alt+Up"))),
    (TreeKey::Down, key(Key::ArrowDown, false, true, alt("Option+Down", "Alt+Down"))),
];

/// The hint of a verb's key, as the menus write it.
pub(in crate::egui_app) fn hint(verb: TreeKey) -> String {
    KEYS.iter().find(|(v, _)| *v == verb).map(|(_, k)| k.hint()).unwrap_or_default()
}

/// The verb whose key was pressed in this frame, if any.
fn pressed(i: &InputState) -> Option<(TreeKey, Shortcut)> {
    KEYS.iter().copied().find(|(_, k)| k.fires(i, false))
}

/// Run the key of this frame on the selected operation. `typing`: a widget
/// has the keyboard.
pub(in crate::egui_app) fn run(ui: &mut Ui, state: &mut State, typing: bool) {
    let ctx = ui.ctx().clone();
    if typing
        || kit_window::any_open(&ctx)
        || solidcraft_ui_kit::Menu::any_open(&ctx)
        || egui::Popup::is_any_open(&ctx)
        || ctx.memory(|m| m.top_modal_layer().is_some())
    {
        return;
    }
    let Some((verb, k)) = ui.input(pressed) else { return };
    let Some(name) = state.selected_operation() else { return };
    // The key is the operation's now: the kit Browser does not also move its
    // cursor or ask for a rename.
    ui.input_mut(|i| {
        let mods = i.modifiers;
        i.consume_key(mods, k.key)
    });
    let code = match verb {
        TreeKey::Rename => tree_menu::MENU_RENAME,
        TreeKey::Duplicate => tree_menu::MENU_DUPLICATE,
        TreeKey::Up => tree_menu::MENU_UP,
        TreeKey::Down => tree_menu::MENU_DOWN,
    };
    tree_menu::act(&ctx, state, &TreeMenuTarget::Operation(name), code);
}
