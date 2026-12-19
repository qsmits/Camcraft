## #7534 - the Operation graph becomes a dock panel under View > Panels

The maintainer tested head f78aa1309 on his Windows build and found three
defects: (1) the graph is not an egui-snarl graph like the sheet metal
editor; (2) the window cannot be resized well and cannot be docked; (3) the
toggle is in the debug area of the status strip, not under View > Panels.

**Decided.**
- The pane is a normal dock panel (`Tab::OperationGraph`, panel kind
  `camcraft.operation-graph`, instance `operation-graph`), with the same
  spec as the other side panels: it docks left, right and bottom, floats,
  resizes, closes, folds and joins a card as a tab. It opens the first time
  as a tab beside Properties, like Machines, AI Chat and Debug info. This
  replaces the kit window of the first head and fixes defect 2.
- The toggle is the row "Operation graph" of View > Panels (both the menu
  bar submenu and the ribbon's Panels door), with a checkmark that follows
  the dock (`Panel::OperationGraph`, `PanelsOpen::operation_graph`). The
  status strip door is removed. This fixes defect 3.
- The setting "DEBUG Operation graph" stays, with the same `prefs.json` key
  (`debugOpGraph`, written only when on) and default OFF. The issue asks for
  a pane that is hidden while the setting is off. The setting now lists the
  row under View > Panels; it no longer adds a status strip door. While it
  is off, the row is not listed, and the workspace closes the panel on each
  frame (so a saved panel setup that names it cannot build it). Turning the
  setting off closes an open panel. A `prefs.json` from the first head reads
  the same.
- The panel is closed on a fresh State and after Reset layout.

**Defect 1** was first left out (a new dependency is the maintainer's
decision). The maintainer decided it on #7534 (comment 7853434117); the
entry below records how it is done.

**Why.** The panel engine already gives dock, resize, float and tab to each
kind in its registry, so a new kind is the smallest correct change. Keeping
the setting keeps the issue's rule (pane not visible while off) and the
prefs file unchanged.

**Dropped.**
- Listing the row always and dropping the setting: against the issue text
  (hidden while the setting is off).
- A hand-made pan, zoom and node drag canvas instead of egui-snarl: the
  maintainer asked for the snarl editor.

**Cost to change later.** Removing the setting gate is one filter
(`layout::listed`) and one check in `Workspace::settle`. A snarl canvas
replaces only the body of `operation_graph.rs`; the panel wiring stays.

## #7534 - the Operation graph is an egui-snarl node editor (vendored egui-snarl 0.13.0)

**Decided.**
- The pane draws the stage trace in an egui-snarl node editor
  (`operation_graph/view.rs`, `StageView: SnarlViewer<StageNode>`), the
  same crate and the same editor behaviour as the maintainer's sheet metal
  editor and terraform-wired: nodes drag and select, the background pans,
  the wheel zooms, a double-click fits, wires are snarl wires. Each node
  shows its title, a role tag (input or stage), an "In" row (stages only),
  an "Out" row and a status line ("not available", "ran" or "refused:
  reason"; red for a refusal).
- Read-only. The viewer's connect, disconnect and drop calls do nothing,
  and it has no graph or node menu, so the editor cannot add, remove, join
  or cut a node or a wire. A node move writes only `State::op_graph_layout`
  (`Layout`: the operation name and one position per node, in graph
  units). The graph is built again from the trace in each frame at those
  positions, so the stage data always comes from the trace. The positions
  stay across frames while the same operation with the same nodes is shown;
  another operation, a different node count or a non-finite position starts
  again from the first layout (column = one more than the deepest source).
  The layout is not saved in the project or `prefs.json`. `Layout` also
  keeps the view transform that the editor reports (`current_transform`),
  so a test can find a node on the screen; pan and zoom stay in egui memory.
- Node text is not selectable, so a drag on any text of a node moves it.
- Dependency: `egui-snarl` 0.13.0 (MIT OR Apache-2.0), with `egui-scale`
  0.7.0 (MIT OR Apache-2.0) from crates.io. On the maintainer's order it is
  vendored in `vendor/egui-snarl`: third-party code under its own licence
  (licence files kept), not CamCraft code. `src/` is the published crate
  (only the line ends are LF in git); the only changes are in its `Cargo.toml` and listed in
  `vendor/egui-snarl/PATCHES.md` (egui pinned to `=0.37.0`, so it takes the
  workspace's patched SolidCraft egui; dev-dependencies, the unused
  `egui-probe` feature, examples and images removed). `cargo tree -d`
  shows no second egui. The root `Cargo.toml` excludes `vendor/` from the
  workspace members, so no CamCraft lint or gate runs on third-party code.
  Only `camcraft-ui` uses it. Notice in `assets/ui/LICENSES.md`.

**Why.** The maintainer asked for the snarl editor of his other projects.
Vendoring keeps the crate on the one workspace egui. Building the snarl
from the trace in each frame keeps the trace the only record; only the
positions are pane state.

**Dropped.**
- The crates.io `egui-snarl` as a plain dependency: it resolves to the same
  egui today, but the maintainer ordered the vendored copy so that it can
  never pin or pull a second egui.
- The node-selection patch and `request_fit` of the maintainer's other
  vendored copies: a read-only pane does not need them (upstream selection
  is Shift+click, and a double-click fits).
- Keeping a `Snarl` in `State`: the trace would be stored twice.
- Saving the layout in the project: it is debug view state.

**Cost to change later.** Moving to the crates.io crate is one line in the
root `Cargo.toml` and the removal of `vendor/egui-snarl`. Saving the layout
is one field in prefs.
