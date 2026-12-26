## #9096 - 2D Contour, level link Keep down beside a "Do not touch" item: a ring over uncut stock ends the stay

**What was decided.** Before a level stays down, the ring itself is read
against the cuts that are already posted, as #9057 does for the lead-out. If
more than one stepdown of stock stands under it, the level does not stay
down. The tool retracts and enters from above, and the check of #8529 cuts
the ring one stepdown at a time. A note gives the reason.

**Why.** With Blend turns, a low item near an inside corner changes the blend
that fits there from one level on. The ring of that level then runs over a
part of the corner that no level above cut. It cut 5.5 to 8 mm at a stepdown
of 4 mm, with no note.

**Dropped.**

- To cut the ring of each level with the smallest blend of all levels: the
  levels above the item then lose a blend that fits, and each level needs the
  plan of the levels below it.
- To keep the blend of the level above: it does not clear the item.
- To check only contours with Blend turns: the check reads the cuts and is
  correct for each cause, so the cause is not a condition.

**Saved projects.** The contours of #9057 (a "Do not touch" item and the level
link Keep down) take a second salt in `stamp_9057.rs`. A path that was saved
between the two fixes reads Stale one time too.

**Cost to change later.** Low: `stay_down` in `contour_avoid_stay.rs`. A
change of its result needs a new salt.
