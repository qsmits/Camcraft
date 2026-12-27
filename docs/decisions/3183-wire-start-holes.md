## #3183 - A wire setup keeps its start holes, tied to the holes that are drilled

**What was decided.**

1. A setup keeps a list of start holes: X and Y in the frame of the part, and
   optionally the hole of a Drill operation that makes it. The list is a
   component of its own on the setup, one undoable command, and the optional key
   `start_holes` in the project file. There is no version step: an older build
   drops the key, and with it the checks that read the holes. A project without
   start holes saves byte for byte as before.
2. The tie is read from the operation as it stands. It names the key of the
   operation, so a rename keeps it. A deleted, suppressed, changed or too shallow
   drilling breaks it by name. It never moves to another hole.
3. A drilled hole is a way through when, at every height of the stock that the
   wire setup cuts, its real section leaves the wire's radius and 0.02 mm. The
   cone of the drill's point counts.
4. The post refuses a Wire Contour whose start stands on a tied hole that is not
   made. In a setup that turns or flips the part it also refuses a start on the
   part numbers of a hole, where no hole stands in that setup.
5. A start in the stock on no known hole, or on the edge of the plate, is a
   warning of the post gate and a row in Issues. The post still writes.
6. One command puts another wire on every Wire Contour of a setup. It is refused
   by the name of the contour whose condition states another wire.

**Why.** A wire that is not threaded through a hole stands in solid steel. The
program did not know which holes were there. CamCraft does not know every hole in
the blank of the shop, so an unknown hole is a warning and not a refusal.

**Dropped.** A start hole that moves with its drilling (a silent change of the
threading point). A guess for a setup where the part stands on its side: it has
no start hole of the top face. Bored and milled holes as a source of a tie; they
can follow in `start_hole_tie::drilled`.

**What it does not change.** The wire laws read the stock as before. A drilling
whose stock the wire setup takes over is still refused, for the laws do not read
what the drill left: the wire setup needs its own stock.

**Cost to change later.** One component, one key and one module of checks.
