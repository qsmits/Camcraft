## #8127 - A Face refuses a stepover that its tool does not clear in one row

**Decided:** A Face with more than one row refuses a stepover that is wider than the width its tool cuts at the face. The text gives the stepover and the largest permitted value. That width is the cutting diameter at the tip plane less two corner radii, and one function gives it (`Tool::face_width`). An end mill clears its diameter. A bull-nose clears its flat. An indexable mill with a lead angle under 90 degrees clears `DC` less two nose radii, not the larger diameter that it sweeps at the top of its cut: the built-in 45 degree face mill (DC 50, 60 mm swept) clears 48.4 mm. A bull-nose with no flat (the corner radius is half the diameter) cannot face more than one row, and the text says which tool to use. The 2D Pocket and the Face use one refusal function (`face_rows::within_reach`). The stepover limit, the edge rows, `face_to_size` and the stamp all read `Tool::face_width`.

**Edge rows:** #7115 ran the outer rows of a bull-nose past a free edge by the corner radius. The overrun is now half of the diameter less that width, so the flat of a mill with a lead angle also reaches the edge. Where one row is enough and only one edge is free, the row moves its flat to that edge if the centred row does not cover it. A mill with a lead angle cannot put its flat against a wall. There the row stays tangent, and the path says how wide the band is, as lost coverage: the Face reads incomplete, not `ok`.

**Why:** Past the diameter a rib of full height stays. Between the flat and the diameter of a bull-nose a ridge up to the corner radius high stays above Cut Z, on a surface that the operation promises flat. #7115 already treats that ridge as a defect at the stock edge.

**One row:** a face that one row covers reads no stepover, so it still generates.

**Stale caches:** a saved Face reads Stale one time if its stepover is refused now, or if its tool has a flat narrower than its diameter, because its edge rows can move. A Face with a square end mill at a permitted stepover keeps its stamp.

**Dropped:** The 2D Pocket limit (the diameter) for a bull-nose Face: it accepts ridges as high as the corner radius. The true tangent flat of a nose under a lead angle, which is a little wider than `DC` less two radii: the smaller value is safe at each angle. A warning in place of a refusal: the Prime Directive refuses a wrong output. A new default stepover from the tool: the maintainer decides that. Until then a new Face with a 2 mm end mill refuses its default 3 mm and names 2.000 mm.

**Change later:** `Tool::face_width` is the one place for the width. The 2D Pocket still accepts a bull-nose stepover up to the diameter. The note about the area beside a bridged hole still reads the full diameter.
