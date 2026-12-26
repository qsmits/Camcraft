## #7530 - Face on the operation page; start and exit are automatic until picked

**Provisional (ops proposal O8, O12; the owner reviews them later).**

- The Face is on the group page: Tool, Geometry, Heights, Passes. It has no Entry and exit group and no Accuracy group, because it has no rows there; its Start and Exit rows sit on Geometry. Each group folds to one line: the tool, the feed and the coolant; the area with the start and the exit (automatic or picked); the heights as program Z; the stepover, the levels and the holes rule.
- The fifth milling group is named "Entry and exit" (it holds the entry, the leads, the start and the exit). Fallback: "Lead in / Lead out".
- A start or an exit is never required. With no pick the row reads `Start  Automatic · <what the planner does>` with "Type X Y" and, where the kind has a viewport pick, "Pick start". With a pick it shows its X and Y rows and "Automatic", which clears the pick. The "... stated" check boxes are gone from the Face, the hole kinds, the closed-loop kinds, the 2D Offset and 2D Adaptive, the Slots, the Contour and the wire.
- After "Automatic" the Face names the corner where it starts and ends. The other kinds say that the operation picks its own point; what the planner does is in the hover.
- A drill page has one feed, the one that posts, and a number typed there goes to both stored feeds. A tap shows its pitch at its speed and no field. Dropped: a second row for the feed that no drill cycle reads.
- The cycle that Auto picks is named only where the page can know it. Dropped: the cycle of the first hole for all of them.
- The "Auto" that gives an automatic value back stands before its field. Dropped: "Auto" inside the field, over the number.
- A folded group says how many of its edits are not applied. Dropped: a group that cannot be folded while it holds an edit.

**Considered and dropped.** A single [Pick] with no typing (the proposal's row): the shop types coordinates, and the seed of "Type X Y" keeps the hole and slot seeds that the old switch gave. The Face label renames of 3.3 (Cut Z to "To"): they wait for the Face engine change that is under way.

**Cost to change.** `start_exit_rows::point_rows`, `op_page/table.rs` (`GroupId::title`), `op_page/table_kinds.rs`.
