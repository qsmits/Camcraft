## #8953 - 2D Contour beside a "Do not touch" item: the lead-in height no longer turns off the extra pass

**What was decided.** The check for standing stock at a new ring start
(#8529) reads the lead-in at the level itself. Before, each entry on each side
read it at the vertical lead-in height over the level. One lead-in needs no
check: the sloped lead-in of the wall side's Plunge, when an earlier cut ran
along the same line, move for move, at most one stepdown higher at each end.

**Why.** Each lead-in ends on the level. Each entry of the bore side, and the
Ramp, the Helix and the Arc of the wall side, goes down to the level, and the
lead-in is cut flat there. The wall side's Plunge stops at the lead-in height,
but its lead-in goes down from there to the level. With a height of one
stepdown or more, the old check read a plane that the level above had cut,
and the extra pass was not made. On the bore side the Ramp then went down in
rapid 3 mm into stock, and the other entries fed 8 mm deep with a stepdown of
4 mm. The issue names Inside only. The pre-read of PR #8990 asked for the
wall side, and a pin measured it: with an arc lead of 5 mm, a Ramp or a Helix
has the same rapid at 1 of 169 places. It is the same line, so it is fixed
here. The pre-read of PR #9015 measured the Plunge: with an arc lead of 8 mm
the end of the lead-in fed 7.4 mm deep.

The stock proof reads a sloped cut at its higher end. Without the exception, a
Plunge that keeps its start would get an extra pass at almost half of the
places. With it, the passes are the same as with no lead-in height.

**Dropped.** To make each entry stop at the lead-in height: that is a new
behaviour for each contour, with or without an item. To refuse the operation:
the extra pass cuts the part within the stepdown. To make the stock proof read
a sloped cut in small parts: that changes the passes of other contours also.

**Saved projects.** A 2D Contour takes a new scoped salt in its stamp
(`stamp_salts.rs`) when it has a "Do not touch" item and a lead-in height
more than 0. Its saved path reads Stale one time and does not post until it
is generated again. This includes Outside with a Plunge. Each other operation keeps its
stamp.

**Cost to change later.** Low. `step_to_start` and `slope_repeats` in
`contour_avoid_start.rs`. A change of them needs a new salt.
