## #7555 - The keyboard set: second keys, and the Browser's operation keys (flow slice 30a)

**Decided.**

- **Second keys, one command.** Cmd/Ctrl+Shift+Z redoes and Backspace
  deletes the selection. Each is a second key on the existing table row
  (`Row::also`), so the command, its undo and MCP stay one. The menus and
  tips show the first key only (Ctrl+Y, Del). Backspace keeps the focus law
  of Del: it never fires while a widget has the keyboard. Cmd/Ctrl+Shift+Z
  fires while typing, as Ctrl+Y does (the history keys).
- **The operation keys act on the selected operation**, not only on the
  Browser row that has the kit's keyboard cursor: F2 renames, Cmd/Ctrl+D
  duplicates, Alt+Up and Alt+Down move it in its setup's program
  (`panes/tree_keys.rs`). Del already works this way, so one rule holds for
  all of them. Each key runs the row menu's own item (`tree_menu::act`):
  the same command, one undo step. None fires while a widget has the
  keyboard, a kit window is open, or a menu or popup is up.
- **They run before the panes draw** and take their key, so the kit
  Browser does not also move its cursor on Alt+Up or ask for a second
  rename on F2. F2 on a model group (no operation selected) still goes to
  the kit, which asks for the group's rename.
- **Enter and Esc were already there.** Enter on the kit's cursor row opens
  its page (the kit `Open` event is the row's click); the focus does not
  move into the page. Esc closes an operation page that has no edits (D34,
  `op_draft_esc.rs`, unchanged).
- **The row menu shows the keys** (kit `Item.shortcut`): Duplicate,
  Move up and Move down now carry theirs; Rename reads F2 from the same key
  list. On macOS the hint says Option+Up, elsewhere Alt+Up.

**Dropped.** New `Cmd` rows for the tree verbs in the command table: they
would put four verbs without a menu-bar place into the ribbon and menu
tests, and the verbs need a target (the selected operation), which the
table's commands do not carry.

**Cost to change later.** Low: the key list is one array in
`panes/tree_keys.rs`, the second keys are one `.also(...)` each.

**Not in this slice** (rest of #7555): End and Home for the view, Ctrl+1
to Ctrl+7 for the standard views, select all. #7561 (a Keyboard settings
page) is separate.
