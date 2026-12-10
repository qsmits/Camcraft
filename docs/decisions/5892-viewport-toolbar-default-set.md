## #5892 - The viewport toolbar starts with the view and orientation controls, and the person edits it

**What was decided.** The floating toolbar at the bottom of the 3D view is
the Display button followed by a person-chosen list of buttons. The default
list is, left to right:

| Button | Command-table row | Reason |
|---|---|---|
| Front view | `view.front` | A standard view: the first thing a person looks for to orient the model (maintainer clarification on #5892). |
| Top view | `view.top` | Same; the plan view a mill job is read from. |
| Right view | `view.right` | Same; with front and top it gives the three views of a drawing. |
| Isometric view | `view.iso` | The one-click 3D overview, kept from the old pill. |
| Orbit tool | `view.orbit` | "Rotate" of the view: latches the drag onto turning the camera. |
| Pan tool | `view.pan` | Moves the view sideways. |
| Zoom tool | `view.zoom` | Moves the camera closer or farther. |
| Frame all | `inspect.frame` | "Zoom to fit": the old pill's fit button and the F key's twin. |

Job commands (Generate `operation.run`, Simulate `inspect.simulate`, Post
`file.post`) are in the catalogue and come after the views only if the person
adds them. The catalogue also offers back, left and bottom views,
perspective/orthographic (`view.projection`), the wireframe switch
(`view.wireframe`) and toolpaths (`inspect.paths`). The bar holds at most 12
buttons (plus Display, inside the kit's 16 slots); where the pane is too narrow the kit folds the tail into its More menu.

**Every button runs its command-table command.** The ribbon's own command
where the table has one (Frame, Projection, Paths, Run, Simulate, Post); a new
`Cmd::Nav` row, in the View menu, for the standard views, isometric, the
orbit/pan/zoom tools and the wireframe switch. The toolbar, the menu and the
ribbon run the same `run_cmd`. A command that the ribbon greys out is faded on
the bar (the kit's `enabled`) and says why on the status line. View state stays immediate-mode and
not undoable (the camera's exemption in AGENTS.md "Everything Is a Command");
Generate and Post are the ribbon's undoable or gated actions.

**Where the choice lives.** The per-user preferences file (`prefs.json`, key
`viewportToolbar`, a list of command-table ids), written at each edit. No
choice is stored while the bar is the default, so a person who never changed
it follows a later default set. An id this build does not know, a repeat and
any button past the limit are left out on read.

**The bar is the SolidCraft kit's `nav_bar` (owner decision, 6 Dec 2026:
"conform to SolidCraft in all cases").** This reverses the first version of
this file, which said the kit has no floating view toolbar: `nav_bar` is that
toolbar. CamCraft hosts it in `viewport_navbar.rs`: it installs a
`navigation_bar::Catalogue` whose slot ids are the command-table ids above
(plus `display`, the Display menu button, always last as in SolidCraft), maps
the `viewportToolbar` preference onto `NavigationBar.slots`, measures the row
with `nav_bar_layout::measure`, calls `nav_bar::show`, and runs the returned
`NavAction` through `viewport_toolbar::press` (the command-table door). The
kit supplies the card, the buttons, the More overflow (a narrow pane folds the
tail, replacing the old "Display alone" compact pill) and the context menu.
The old drawing, glyph and layout code (`viewport_bar_glyphs.rs`,
`viewport_toolbar_glyphs.rs`, `viewport_bar_layout.rs`, the pill painter) is
deleted. The bar's idle state is `Always` (full strength): it floats over a view
the person turns, and the plan for the migration asks for it.

**How a person edits it.** The kit's context menu on the bar: Remove (a
button), Reset, Hide, Customise. Customise opens Settings > Viewport toolbar,
which keeps move left / right, remove, add and "Reset to defaults"; the kit's
drag editor (`navigation_settings` tiles) belongs to the kit's Preferences
window, which CamCraft adopts later (migration slice 8). Hide hides the bar for
the session; the Settings page and Reset show it again.

**Icons.** The kit asks for icons by name (`orbit`, `pan`, `zoom`, `fit`,
`dots`, ...). CamCraft supplies its own masters under those names
(`layout/kit_nav_icons.rs`), added to the installed set; SolidCraft's artwork
needs written permission (LICENSE-BRAND) and is not used.

**Dropped.** Section and cutaway toggles: CamCraft has no such view command
yet. Move, Rotate (part) and Pick through stay in the Display menu: they act on
the part or on picking, not on the view; the Move / Rotate typed-entry strip
stays CamCraft's (the kit has no slot for entry fields) on a kit card above the
bar. The view cube stays until its own slice (the kit view compass).

**Cost to change later.** The default list is `viewport_toolbar::DEFAULT`; a
button is one `Nav` kind with a table row. No MCP tool is added: the
preference is not a document command; a `source:agent` issue can ask for a
view-set tool.
