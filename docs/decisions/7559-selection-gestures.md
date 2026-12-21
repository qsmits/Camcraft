## #7559 - Selection gestures as in SolidCraft

**Decided.**
- Shift+click adds and removes, as Ctrl/Cmd+click does: an edge, a face and a boundary pick. Before, Shift+click on an edge took the whole loop, and Shift+click on a face added it only.
- The whole loop in Edge mode is a double-click on an edge. This is the issue's recommended gesture (the issue leaves the loop gesture to the UI owner). The loop takes the place of the first click's step (`ReplaceOperationGeometry`), so one undo takes the double-click back, as for the tangent faces of #5890. A plain double-click selects the loop, and Ctrl or Shift with the double-click adds it. Alt+click keeps one segment.
- In a boundary row, a double-click on an edge closes the entry around its face loop. A double-click on a face keeps the tangent band of #5890, so Ctrl still toggles it.
- A left drag that no binding takes: the mapping's binding wins, then a Ctrl/Shift drag draws the pick box where a box can add geometry (#979). After that, CamCraft's own mapping (the default) and OpenSCAD's orbit, as before. Each other mapping shared with SolidCraft draws the box on a plain drag where a box can add geometry, and moves no camera elsewhere. The viewport hint line says "left pick/box" for those mappings.
- The hints, the boundary line, two app refusals, the site guide and the Wire EDM guide say the new gestures. So do seven `zh-CN` entries: the five that matched the changed English, and the two hint entries whose keys were already behind their English.

**Where it is decided.** `crates/ui/src/edge_pick.rs` (`queue_edge_pick`, `take_loop`), `crates/ui/src/feature_click.rs` (`ask`, the face toggle), `crates/ui/src/interact.rs` (`queue_boundary_pick`), `crates/ui/src/box_pick.rs` (`armed_plain`), `crates/ui/src/egui_app/nav_presets.rs` (`orbits_unbound_left`, `legend`), `crates/ui/src/egui_app/nav_input.rs` (`left_drag`), and one hook in `crates/ui/src/egui_app/shell.rs`.

**Why.** A user who models in SolidCraft meets the other gestures each time the user changes apps. SolidCraft's own tests at the rev that CamCraft pins (`feb7a6ceaafe7c436fd439ac3932cfeb60b3b636`, `crates/ui-egui/src/prefs.rs`) say that a plain left drag selects in its HFSS and Maya mappings, and its OpenSCAD row binds a plain left drag to orbit. SolidCraft was read for behaviour only, and no code was taken.

**Dropped.**
- Take the left-drag orbit away from CamCraft's own mapping too. That mapping is the default, and its name says that a left drag orbits. A user who wants SolidCraft's left button chooses a SolidCraft mapping in Settings > Navigation.
- SolidCraft's Ctrl+left drag on empty space orbits in every mapping. The issue keeps Ctrl/Cmd+drag for the pick box, so CamCraft keeps it.
- A plain box that replaces the selection. The box adds, as the Ctrl box does since #979. A replacing box needs the box to record how it started. That can come later.
- A binding `Left` with no keys for OpenSCAD, as SolidCraft's table has it. A binding with no keys also matches a Ctrl/Shift drag (`NavKeys::held`), which would take the box away. `orbits_unbound_left` keeps OpenSCAD's orbit instead.

**Cost.** A user of CamCraft's own mapping who took a loop with Shift+click must double-click now. A user of a SolidCraft mapping who orbited with a plain left drag must use the mapping's own orbit (for Fusion's, the right or Shift+middle drag).

**Cost to change.** `orbits_unbound_left` names the two mappings, and `left_drag` holds the left-drag law in one place.
