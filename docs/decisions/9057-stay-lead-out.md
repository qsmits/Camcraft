## #9057 - 2D Contour, level link Keep down beside a "Do not touch" item: a lead-out over uncut stock ends the stay

**What was decided.** Before a level stays down, its lead-out is read against
the cuts that are already posted. If more than one stepdown of stock stands
under it, the level does not stay down. The tool retracts and enters the level
from above. The check of #8529 then cuts the start one stepdown at a time, as
it does for the level links Clearance and Retract. A note gives the reason.

**Why.** An item that is lower than the first level can move the lead-out of
the second level to a new line. The tool that stays down stands on the seam,
under that stock. It cut the new line at the depth of all levels: 8 mm at a
stepdown of 4 mm, with no note. The check of #8529 runs only for a level that
is entered from above, so it never read this lead-out.

**Dropped.**

- To drop the lead-out of that level: the tool then leaves the wall with no
  lead-out, which marks the part. The other level links keep it.
- To step the lead-out down in place: the tool must lift out of the ring for
  each pass and come back. That is the retract, with a second copy of the
  code.
- To refuse the operation: the extra pass cuts the part within the stepdown.

**Code.** The stay of a whole ring moved from `contour_avoid_emit.rs` to
`contour_avoid_stay.rs`. The first file was over 400 lines.

**Saved projects.** A 2D Contour takes a new scoped salt in its stamp
(`stamp_9057.rs`) when it has a "Do not touch" item and the level link Keep
down. Its saved path reads Stale one time and does not post until it is
generated again. The link Auto lifts beside an item, so it keeps its stamp.

**Cost to change later.** Low: `stay_down` in `contour_avoid_stay.rs`. A
change of its result needs a new salt.
