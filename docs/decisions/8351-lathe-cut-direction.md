## #8351 - A turning tool cuts the way it points

**Decided:**

1. **The tool sets the way of the cut.** `turning::Way::of` reads the lathe orientation. Outside: 2, 6 and 7 cut
   toward the chuck, 1 and 5 away from it. In a hole: 3, 7 and 8 toward the chuck, 4 and 5 away from it. It
   follows from the chart that the post already used: a pass needs the contact on its wall and the contact that it
   leads with. *Dropped:* a direction setting on the operation, because it could contradict the tool.
2. **A neutral tip (6 outside, 8 inside) goes toward the chuck.** It can cut both ways. That way is the usual one,
   and the cutting force goes into the chuck.
3. **Orientation 9 is refused for these kinds.** It names the nose centre and no insert. Before, it posted. Facing
   still takes it.
4. **A wall that falls away behind the edge is refused by name** for each tool that is not neutral: a neck behind a
   shoulder, a chamfer at the chuck end, a cone that gets smaller along the cut. The limit is two times the
   tolerance, for the facets and the chords. The same law holds for orientations 1 and 4, which before cut every
   profile. *Dropped:* a free angle for the back of the insert, because the tool data has no insert shape (#892).
   *Cost to change:* one function (`direction::fall`), when #892 gives the angle.
5. **A pass toward the chuck starts in front of the bar.** The nose stands 1 mm plus its radius in front of the
   stock's free end. It goes in at rapid there and feeds from there. When the top of the cut is behind the free
   end, the pass feeds along the bar at its own distance from the part. It cuts what stands in front of the window
   too, never nearer to the part than the pass itself. When a larger part stands in that way, the cut is refused.
   A neutral tool plunges at the top of the cut instead. *Dropped:* a plunge for every tool, because the wall that
   it leaves behind would meet the back of the insert.
6. **The path itself is checked again at the post.** `nose_contacts` reads the leading contact from the moves, so a
   path from an older file cannot post the wrong way. The generation stamp has the orientation too: such a path
   reads out of date and is made again.

7. **A start or exit point does not turn the tool round.** A feed between the point and the pass that cuts the bar
   against the way of the tool is refused by name. A start point for a pass toward the chuck stands in front of the
   free end. *Dropped:* a way round through the air, because the point then no longer says where the first pass starts.
8. **The stepdown of Profile Rough and Multi-Pass is a maximum**, also for the first pass. Before, the first pass took up to
   two nose radii: 1.25 mm with a stepdown of 0.5 on a 44 mm bar. Such a job has two more passes now.

## #8352 - The fixture check of a turning tool

**Decided:**

1. **The edge is read with its full nose** and turning steel is read revolved, on each move. This only adds
   findings. One finding for each move.
2. **Steel that turns is one ring for each fixture**, from its nearest to its farthest point. This is the reading
   that the holder check has. A chuck is one box, thus a disc: a cut below the end of the jaws is refused, also in
   the hole of the chuck. That was so before.

3. **A boring bar's head and shank are read on each move**, not only next to a start or exit point.
4. **A round nose is a circle.** Its box finds the steel near it, and the circle decides. So steel beside the corner of
   the box is clear.

## Where a lathe operation starts and ends

**Decided:** each lathe operation, the axial Drill too, starts and ends in front of the bar. These moves are part of its own
path (`turning::ends`), so the viewport, the simulation, the stamp and each check read them. The post adds no move.

1. **In front** is 1 mm of air between the bar and the whole edge: the nose circle, the full width of a blade. The point that
   the program writes is not used. A clearance height under the end of the bar moves up to that place, for the way in
   and the way out only.
2. **The way out is along the axis**, at the radius where the kernel leaves the work. The next operation moves the tool in or
   out, and it is in front of the bar then. *Dropped:* a correction at the post, because no check saw those moves, and
   the operation before could still end beside the bar.
3. **The rapid between two operations** is in no path. The post judges it as the whole rectangle between the two points,
   because a control need not run G00 as a straight line. Steel in it holds the post.
4. **The swing of the turret is not checked.** No machine file states it. A program with a tool change says so once.
5. **The tool note names its chart** (`LINUXCNC ORIENTATION 2`). Fanuc numbers the same outside tool 3. The post writes G40,
   so the number changes no motion.

## The depth of a turning pass

**Decided:** a pass that cuts much deeper than it is made for is named with its depth (`heavy_cut`). A finish before its
rough was held only because it left the bar at rapid. Now each of its moves is a feed, and the depth is what is wrong.

1. **The depth comes from the stock that the checks have**: the revolved bar less the drills, the turning operations and
   the passes before. It is measured square to the pass. *Dropped:* a run of the stock simulation for each operation.
2. **To look at above 1.5 mm on radius** for a finish, a chamfer, a taper and a bore. For Profile Rough and Multi-Pass
   the limit is the stepdown, and the small radius that the pass before leaves in the corner of a shoulder.
3. **Held above the cutting length of the insert**, the length that the tool states. The catalog insert states 8 mm for a size
   of 16 mm. That is one half of the edge, the low end of the usual one half to two thirds.
4. **A boring bar states no edge**, so its depth is only to look at. Its head in uncut stock is held already (#146).

**Limits:** a move along the face of a shoulder has no depth on radius and is not read. Without a readable stock there is no
depth, and the note on the path says that no stock was read.
