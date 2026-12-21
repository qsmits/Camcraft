## #7534 - Dock zones below the 3D view and across the whole window

Context: the maintainer's test of PR #7568 on Windows. A panel docked at the
bottom was only as wide as the left part of the window, and the Operation
graph opened as a full-height column that took two thirds of the 3D view
("like this is very cramped"). He asked for a zone directly below the 3D
view and a zone across the whole window above the status strip.

**Decided:**

1. **Whole window width, above the status strip.** This is the panel
   engine's own bottom row: it already spans the workspace area, and the
   side columns stand on it. The defect was each panel's width bound: 900
   points, except the Issues card. Each panel now has the bottom row's
   bound (10 000 points), and the side columns keep the old 900-point
   bound through the registry's side-width intervals. Saved column widths
   are in 160..900 already, so they load unchanged.
2. **Below the 3D view, between the side columns.** The engine (SolidCraft
   `panel-layout`, pinned upstream rev) has no such zone: its zones are
   Left, Right, Bottom (full width), Floating and Window. We do not fork
   the engine. The zone is the engine's own floating card with the fixed
   section id `below-view`. Each frame, our seam pins it to the bottom of
   the room that the docked cards leave the view, at the full width of that
   room, and the view takes the room above it. So the card keeps the kit's
   header, tabs, fold and close, and the drag targets of the other zones.
   It resizes by its top edge: a move that keeps its lower edge is a
   resize. A move of its lower edge away from the view by more than 48
   points makes it a free floating card. A free floating card whose lower
   edge the user drops within 48 points of the view's lower edge (with its
   middle over the view) snaps into the zone. A saved setup stores it as an
   ordinary section, so no new field is in the file. A setup with no such
   section (each older one) loads as it was.
3. **The Operation graph opens below the 3D view.** Each open of a closed
   Operation graph goes into the zone, at a third of the view's height. The
   older "tab beside Properties" rule stays for Machines, AI Chat and Debug
   info only. The first open moves no column.
4. **The 3D view keeps a least size: 320 x 200 points.** The card below
   the view never makes the view lower than that. After a change of the
   layout in a window that kept its size (a drag, a resize, a panel that
   opens), the side columns give back width (widest first) and the bottom
   row gives back height until the view has its least size again, or the
   cards are at their least size. A change of the window size alone moves
   nothing, so a small window does not shrink the widths that the user set
   for a large one.

**Dropped:**

- A fork of `panel-layout` with a new zone: a large upstream change, and
  it would cut us off from the pinned upstream rev.
- A second panel engine for the strip under the view: a card could not be
  dragged between two engines.
- Header buttons ("dock below the view") on each card: the kit draws a
  header action as an icon only. No icon of the kit set says this, and an
  invisible button is worse than none. The drop on the band is the gesture.
- A live drop hint for the band while a card is dragged: the kit's drag
  preview is internal; a follow-up can add one if the maintainer asks.

**Cost to change later:** the zone is in one module
(`crates/ui/src/egui_app/workspace/below_view.rs`, with `view_min.rs` for
the least size). If upstream gets a real "below the view" zone, a one-way
step can move the `below-view` section into it at load.
