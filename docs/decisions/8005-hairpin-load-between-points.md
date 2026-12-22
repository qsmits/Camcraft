## #8005 - The hairpin load reading holds at each point of a move

**Decided.**

- `load::over` no longer reads points at a fixed distance of 0.1 mm. At each
  point it takes the room: the limit less the distance to the nearest path cut
  before. The next point is that room farther along the move (`first_over` in
  `crates/pathkernel/src/hairpin/load.rs`).
- A point with less than 1/1600 of the step of room (0.001 mm at the step 1.6)
  is over the limit. This is also the least advance, so the reading ends.

**Why.**

- The distance to a path changes at most as fast as the length along the move.
  Thus no point is over the limit from a point up to its room farther along. A
  plan that passes has no load above its limit, also between the points.
- The points at 0.1 mm missed up to about 0.05 mm. The pocket of the issue took
  1.5202 mm at a limit of 1.5 mm.

**Effect** (6000 regular polygons with 4 to 9 corners, radius 18 to 36 mm, tool
R2, stock to leave 0.5, step 1.2, cap 6):

| Reading | Planned | Planned with a load above the limit | Refused `HAIRPIN_LOAD` |
|---|---|---|---|
| points at 0.1 mm | 4691 | 12 | 299 |
| this one | 4860 | 0 | 80 |

- The 12 pockets are now refused by name.
- 181 pockets that were refused now have a plan. In the pockets that were read
  in detail, a biarc ended on the next front beside an uncut part. That is
  exactly two steps, the limit of a biarc, and rounding decided if it passed.
  Now it has no room, the stage uses its retry from the start of the branch,
  and each cut takes one step.
- The planning time of the sweep went from 98.7 s to 115.2 s (sum over 12
  threads).

**Dropped.**

- The limit less half of the point distance (the fix that the issue names): it
  refuses each load in the last 0.05 mm below the limit, and that share grows
  for a small step.
- More points at a fixed distance: it makes the gap smaller and does not close
  it.

**Cost to change later.** Low. One function and its tests.
