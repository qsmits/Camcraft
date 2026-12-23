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

## #8352 - The fixture check of a turning tool

**Decided:**

1. **The edge is read with its full nose** and turning steel is read revolved, on each move. This only adds
   findings. One finding for each move.
2. **Steel that turns is one ring for each fixture**, from its nearest to its farthest point. This is the reading
   that the holder check has. A chuck is one box, thus a disc: a cut below the end of the jaws is refused, also in
   the hole of the chuck. That was so before.

## The first rapid of a lathe operation

**Decided:** when the first rapid ends beside the bar, the post writes the point in front of the bar first. Before, a
groove, a part-off or a pass away from the chuck after a drill went in one line from the axis through the bar. A path
that opens beside the bar, because its clearance height is under the free end, comes in from 1 mm in front of the bar
at its own radius. A boring bar that would stay inside the stock is held by name. *Dropped:* the point for every
operation, because a path that starts in front of the bar does not need it. *Dropped:* a hold for each low clearance
height, because the way round is safe.

**Not changed:** the turret still turns to the next tool where the last operation left it, at its clearance height. The
post writes no home move between two tools.

**A finish before its rough** is not named any more. It was held only because it left the bar at rapid. Now each move
through uncut stock is a feed. How deep a cut may be is not judged.
