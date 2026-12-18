## #7555 - Keys shared with SolidCraft: redo, delete, fit, home, views, select all, Escape

**What was decided**

- A table row can have more than one key (`Row::also`). The first key is the tip's key; the menu row lists all keys (`F, End`).
- Redo: Ctrl+Y and Ctrl+Shift+Y stay; Ctrl+Shift+Z (Cmd on macOS) is added. It fires while a text field has focus, as the other history keys do.
- Delete: Backspace is a second key of the Delete row. A focused text field keeps Backspace.
- Frame: End is added, F stays. Home runs a new command `Cmd::Home` (row id `view.home`, View menu): isometric view, then fit. The same action runs for a middle double-click in the view (`panes::view_keys::home`). Issue #7556 uses this action for the compass.
- Standard views: Ctrl+1 to Ctrl+7 (Cmd on macOS) are the keys of the existing Front, Back, Left, Right, Top, Bottom and Isometric rows.
- Select all: a new row `edit.select_all` (Edit menu, Ctrl+A). It runs the Geometry page's "Select all" only while a face, edge or vertex pick mode is on and the page takes picks. Otherwise the row is disabled and the key does nothing and queues nothing.
- Escape: the owners keep their first claim. `panes::view_keys::early` reads at frame start whether a menu, popup, modal or focused field owns Escape. `panes::view_keys::late` runs after the dialogs; if nobody consumed the key it queues `Select(None)`, as a click on empty space does.

**Why**

egui closes a popup without consuming Escape, so only a frame-start reading is true. Running the clear after every dialog and drag lets each owner consume the key first, so the order of owners (dialog, menu, drag, Measure, alignment draft) is unchanged.

**Dropped**

- A second key table for the extra keys: one row, several keys, so the one-key-one-command test still covers all of them.
- Clearing the selection while a page swallows viewport clicks (`op_pick_locked`): a selection click is refused there to protect an open draft, so Escape keeps the same law.
- Blocking view keys while a dialog is open: a view key changes the camera only, never the document.
- Changing the isometric angle or the compass: that is #7556.

**Cost to change later**

Low. The keys are table rows; the Escape clear is two short functions in `panes/view_keys.rs`.
