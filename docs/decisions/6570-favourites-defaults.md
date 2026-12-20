# #6570: favourites and the default of the machine library

Decided by: worker, from the owner decisions of 16 Dec 2026 (4: no MCP tool in this slice) and the plan, slice 6.

- **Chosen:** the marks are four keys of the per-user `prefs.json` (`favoriteMachines`, `defaultMachine`, `favoritePosts`, `defaultPost`), each written only when it holds something. An id is the machine's mount path. A blank or repeated id is dropped when the file is read; an id that names nothing stays, so a file that comes back brings its star back. The Post library takes the two post keys in the next slice.
- **Chosen:** the star is a cell in the row (pointer only: the row stays the one Tab stop) and a button in the detail card ("Add to favourites" / "Remove from favourites"), which is the keyboard's way. The Favourites segment is the last source segment (see "Changed after #7743").
- **Chosen:** "Set as default" is a footer button next to the file actions. It marks the machine and changes no setup. The rule "a new setup takes the default" is not in this slice (it changes which machine writes a program: plan section 5).
- **State word:** "refused", then "in use", then "default", then "this session". One word for each row. A default that names no machine of the catalogue shows as "default missing" in the count line.
- **Star artwork:** no star glyph is in the kit's icon set, so `star` and `star_filled` are our own masters under kit icon names (`layout/kit_icons.rs`), painted by the kit's icon painter (kit gap G2 of the plan).
- **Dropped:** a star sort that is a column of its own in the table menu; the star column sorts like the others (favourites first).
- **MCP:** none. A follow-up issue "MCP: library favourites and defaults" is still to be filed.

## Changed after #7743 (UI owner's decision, 19 Dec)

Decided by: the UI owner. His words, short: the machine files that a user adds are ordinary rows of the list and get no special treatment; they are starred by default, and the user may unstar them. The segments are named for the user's view of them.

- **Chosen:** the sources are All, Shipped, "My machines" (the machine files that the user added: main's "Mine" of #7743, renamed), In project, and "Favourites" (the starred machines). The rows of a user file are ordinary rows: they show in All and in their source like any other.
- **Chosen:** a machine file that the user adds (new, duplicate or save-as in the editor; a file kept for the session by a pick or a drop) gets its star. A file that the session already held keeps the user's choice, so an add of the same file again does not undo an unstar. The editor's plain save of a listed file stars nothing.
- **Chosen:** a one-time migration. When the catalogue is first read and the preferences do not say that the migration ran (key `machineStarsSeeded`), each user machine file is starred and the key is written. A user who had files under "Mine" sees them under "Favourites". After that an unstar is respected, also after a restart. Dropped: a rule "a user file with no stored star state counts as starred" on every load; it would bring back each star that the user took off.
- **Chosen:** the start filter is "Favourites" when the catalogue holds a starred machine, else "All" (the aim of #7699 and #7743: never an empty first page). It replaces "Mine when the user has a machine file". The machine in use stays visible in every filter (main's rule of #7743, kept).
- **Dropped:** a separate "Mine" source with its own rule, and an "added by me" mark on the row.
