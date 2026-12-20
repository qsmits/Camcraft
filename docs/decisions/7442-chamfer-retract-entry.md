## #7442 - the 2D Chamfer entry feeds from its retract plane

**Decided.** When a 2D Chamfer states a retract plane, its first entry
rapids to clearance over the start point, rapids down to the retract plane,
and feeds only from there. The retract plane is clamped at clearance. This
holds for closed loops, for open runs, and for open runs with a tip offset.

**Why.** The retract plane is the height that the user states as safe for
a rapid. The generator already used it for the hops between loops, but not
for the first entry, which fed down from clearance. `validate` refuses a
retract plane under the top plane, so the new rapid never goes into the cut.

**A chamfer with no retract plane does not change.** The issue says both
that the entry stops a gap above the top when the plane is unset, and that a
chamfer without a retract plane keeps its path. The second is the "Done
means" line, and it is the safe one: with no stated plane, the generator
does not know of stock that stands above the top plane.

**The typed plane is the stop.** The entry does not go lower than the
retract plane when that plane stands more than the plunge height over the
top. The user stated the plane, so the rapid stops there.

**Caches.** A scoped salt (`stamp_7442`) makes a chamfer with a retract
plane read Stale one time. Every other operation keeps its stamp, so
`GENERATOR_OUTPUT_VERSION` does not move.

**Dropped.** To state the top plane to the level walk (`with_top(top_z)`),
as 2D Contour does. It changes the path of a chamfer with no retract plane.

**Cost to change later.** Small: one line in `chamfer.rs`, one in
`chamfer_open.rs`, and one block in `emit_offset_rides`. A later change of
the unset case needs its own salt and moves the catalog NC.
