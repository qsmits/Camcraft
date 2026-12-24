//! #8476: a window over the scene owns the keyboard. While a library,
//! editor or guide window is open, the keys that act on the scene
//! selection (Delete above all, also Copy, Paste and the view keys) do not
//! fire: the user looks at the window, so a key must never change the
//! document behind it unseen. The history keys still fire, as they do
//! while a text field types (the `typing` law of `Shortcut::fires`), and
//! the menus still reach every command with the pointer.
//!
//! The passive readers (G-code, Report, Tips, Keyboard shortcuts) hold no
//! selection of their own and leave the keys with the scene.
//! Provenance: our own keyboard law; no vendor material consulted.

use egui::InputState;

use super::table::{Shortcut, TABLE};
use crate::state::State;

/// The open window that owns the keys, by its title; `None` leaves them
/// with the scene.
pub(in crate::egui_app) fn window_on_top(state: &State) -> Option<&'static str> {
    [
        (state.tool_library.is_some(), "Tool library"),
        (state.tool_shape_editor.is_some(), "Tool shape"),
        (state.guided_tool.is_some(), "New tool"),
        (state.fixture_lib.is_some(), "Fixture library"),
        (state.machine_editor.is_some(), "Machine editor"),
        (state.machines_pane.window.is_some(), "Machines"),
        (state.post_dialog.is_some(), "Post"),
        (state.post_window.is_some(), "Post process"),
        (state.setups_ui.guide.is_some(), "New setup"),
    ]
    .into_iter()
    .find_map(|(open, title)| open.then_some(title))
}

/// A scene key that the window on top held says so on the status line, so the
/// press is never lost without a word. Delete belongs to the window
/// (`input_owner::remove`); `lost`: no window took the one of the last frame.
pub(super) fn say_held(i: &InputState, state: &mut State, typing: bool, lost: bool) {
    let Some(title) = window_on_top(state) else { return };
    let delete = |k: &Shortcut| k.key == egui::Key::Delete;
    let mut keys = TABLE.iter().filter_map(|r| r.key);
    let held = if lost { keys.find(delete) } else { keys.find(|k| !k.typing && !delete(k) && k.fires(i, typing)) };
    if let Some(k) = held {
        *state.status = format!("{} did nothing: the {title} window is open. Close it to act on the document.", k.hint());
    }
}
