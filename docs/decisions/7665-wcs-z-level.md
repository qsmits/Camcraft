## #7665 - The WCS page's Z level follows the cell that placed the origin

**Decided.** The page remembers the compass cell (page button or viewport
marker) that placed the WCS last, with its anchor source and setup. When the
Z level changes and the world origin of the active setup is still exactly
that cell's point on the same source, the page places the same cell again at
the new level: one more `SetWcs`, so one undo step. When the origin was
placed another way (typed, picked, changed source or setup), it does not
move, and the page shows "The origin was not placed from a cell: click a cell
to place it at this Z level." The note shows only while a WCS is placed.

**Why.** The issue's first expected option. The check reads the world, not
the memory alone, so an undo, a typed value or a pick can never make a level
change move an origin that the user did not place from that cell.

**Dropped.** Always re-applying the last cell (would move a typed origin);
disabling the Z level after a non-cell placement (hides a control that still
sets the next click). The "mid-height of stock" header text reads the placed
origin, so it follows by itself once the origin moves; it is not changed.

**Cost to change.** Small: one UI module (`crates/ui/src/wcs_anchor_z.rs`)
and one `WcsUi` field. No document or command change.
