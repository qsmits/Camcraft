## #4895 - Step b3: the hairpin turn stage (3h)

**Decided.**

- Step b3 is row b3 of section 7.3 of `docs/design/path-kernel-k0-rev3.md`:
  "hairpin (3h): new stage (4.3)", law `hairpin_turns`. The stage is
  `hairpin::hairpin(region, field, order, input)` (`crates/pathkernel/src/hairpin/`).
  It reads the b1 field and the b2 order and returns `Verdict<HairpinPlan>`
  (done, with a `Note` for each shortened turn-back) or a refusal of the new
  `Stage::Hairpin`. No a1 to a8, b1 or b2 interface changes (`Stage` gets the
  value that design 2.1 names). Nothing calls it; behind `CAMCRAFT_PLANNER`;
  no default changes; posting stays held. The stage is pure.
- **One stroke for each branch of each front**: the cut along the front, one
  half circle turn-back of radius `d/2`, the return on the front `d` behind,
  and the biarc into the next front. The plan lists the strokes by rank
  (branch A first), then by front; the link (b4) orders the lifts. The list
  is not a cut order: the rank of a branch can change from front to front, so
  the strokes of a front are cut after those of the fronts before it (review
  6422323311; the list is kept, the later steps read it).
- **The geometry is exact.** A point `d` behind a front point is on the
  shortest path to it (b1), so the front `d` behind has the centres of the
  front with the radii `d` smaller (an involute piece of radius below `d`
  has no such curve: the stroke does not use it). The turn-back is the
  circle tangent to the front at the end of the cut, on the side of the
  centre: its half circle ends on the front `d` behind, heading back, for
  every curvature. The biarc is the half circle of radius `(d + step) / 2`
  from the end of the return: it ends on the front `d + step` ahead of the
  return, which is the next front, with the front's tangent (two equal arcs;
  one circle). At `d = 5`, step 1.6 the radius is 3.3, the wall stop of the
  design (4.3, Q6).
- **Climb** is the direction of the sweep about the centres of the front
  (the uncut side is on the right): cut G3, turn-back G3, return G2, biarc
  G3. A branch is turned into that direction (b1 stores the two branches of
  a front in opposite directions). Feed class of a move (Q7): cut and return
  `Cut`, turn-back `Turn`, biarc `Corner`.
- **The cut end.** For each diameter of the list (5.0, 4.0, 3.2, 2.4 times
  `step / 1.6`, Q5) the stage takes the longest cut (the end of the branch,
  then every 0.2 mm back) for which the turn-back fits (inside the region,
  g <= rho along it), the return ends at least the wall stop from the clearing
  boundary, and the biarc fits (inside, g <= rho + step); the first diameter
  with such a cut wins. None: `HAIRPIN_NO_ROOM`.
- **The return runs the whole front behind** (review of PR #7639, finding 1).
  The return may end before the start of its own cut, at the wall stop: that
  material is cut already. A bound at the start of the cut made each return
  end there, so the cuts got shorter from front to front and 371 places of
  control 4 (0.8 mm grid) stayed uncut with no diagnostic. The stage now
  also measures, for each branch, the length of the front that its cut does
  not reach (before the start of the cut and after its end), and refuses
  ([`HAIRPIN_UNCUT`]) when the first cut that fits leaves more than 4 wall
  stops (13.2 mm at the step 1.6): the next diameter is tried first.
- **The region check is exact** (review of PR #7639, finding 2). Each move is
  cut at the points where its circle meets an edge or a vertex of the
  clearing region, and the middle of each part is tested; no move leaves the
  region between two checks. g is still checked at the middle of each cell
  of 0.5 mm.
- **The return end** is the last sample of a grid of 0.2 mm on the front
  behind, going back from the turn-back, with a distance of at least the wall
  stop to the clearing boundary (the samples near the wall at the turn-back
  are skipped: the turn is at a wall). If the biarc does not fit there (a
  wall that is not square to the front is nearer to the biarc than to its
  start) the end moves toward the turn-back, to the next sample that is free
  and fits.
- **The chain.** The biarc lands on the next front at the polar angle of the
  end of the return, 3.3 along from the wall: the cut of the next stroke
  starts there (`Stroke::join` names the branch). It is kept only when the
  landing point is on a piece of the next front (an exact test, 1e-6) and the
  next stroke fits from it; when the landing leaves no room (the branches of
  the fronts change at the island: the diamond pocket from front 4 on) the next
  stroke starts at its own branch start, the biarc of the stroke before is
  dropped, and one note says so.
- Refusals by name, all of `Stage::Hairpin`: `HAIRPIN_NO_ROOM`,
  `HAIRPIN_AHEAD`, `HAIRPIN_LEAVES` (design 4.3), `BAD_HAIRPIN_INPUT` (a step
  or tolerance that is not a positive finite number below 1e12 mm, a
  tolerance not below the step, or an order that is not the order of the
  field) and `HAIRPIN_DIRECTION` (the pieces of a branch do not turn one way:
  the field never gives it; forced by data in `hairpin/path.rs`).
  `LOAD_OVER` is not made here: the new material is held by the g <= rho
  construction reading only (4.3 invariant); the material reading is the
  load stage.

**Readings of the design (the smaller reading each time).**

- The wall stop is measured from each clearing boundary (the island and the
  outer wall), not only from the island: the input is called "the wall stop"
  in 4.3, and a stroke that starts at the outer wall needs the same room.
- The shortened turn-backs keep the wall stop 3.3 (the list names only the
  diameters); only the turn-back and the biarc radius `(d + step) / 2` get
  smaller.
- "A stroke is too short" is: no cut end of this diameter fits. The stage
  does not shorten the cut to make room: it first moves the end of the cut
  back along the front.
- Only the climb direction is an input (design 4.3: "the direction (climb)").
- **Control 4 does not match design 6.4 in two counts.** The stage gives 82
  strokes (41 for each branch: the field has 41 fronts, 21.6 .. 85.6;
  `4895-b1-distance-field.md` question 2) and none of them needs a shorter
  turn-back; design 6.4 says 40 + 40 strokes and "2 of 80". The shortened
  turn-back is tested on a diamond pocket R25 (S at its centre, first front
  12): four strokes of 17 use the diameter 4.0, each with a note. 72 of the 82
  strokes of control 4 end with a biarc into the next front; the other 10 end
  with their return (the last front of each branch and the strokes whose
  biarc lands where the next cut would be too short).

**Why.**

- The parallel curve along the shortest paths is exact and needs no new
  field: it uses the b1 pieces (the centres and radii) and a point test.
- A single half circle is the biarc that is tangent at both ends for each
  curvature of the front; any other biarc has a free parameter that the
  design does not give.
- The grid keeps the stage cheap (the wall distance is evaluated once for
  each grid sample and diameter), and the checks of the stage are
  conservative: the end of the return is always at least the stop.

**Dropped.**

- A search for the cut end or the diameter without a grid (a continuous
  search): the plan moves with small changes of the input.
- A biarc with two different radii (it needs a rule for the join point).
- Tracking the branch of the next front by the rank of the order (b2 says
  the sides are not followed): the landing is found geometrically.
- The distance from the island only for the stop: a stroke that starts at
  the outer wall would have no stop.
- Checking g with the stage at every 0.05 mm: the law does that, against
  the closed form; the stage checks g every 0.5 mm (the middle of each
  cell). The region is not sampled any more: it is exact (see above).
- Subtracting the sample error of the region check from the room: the exact
  check makes it not needed.

**Waits for the maintainer.** The PR stays a draft until his answer.

1. `GRID = 0.2` mm (`hairpin/fit.rs`): the grid on which the end of the cut
   and the end of the return are placed. The end of the return is therefore up
   to 0.2 mm before the exact 3.3 stop (control 4: the nearest return ends 3.366
   from the wall). Option 0.05 (the sampling of the law) was dropped: four times
   the wall distance evaluations for no change of the shape.
2. `CHECK_STEP = 0.5` mm (`hairpin/check.rs`), the spacing of the checks of
   g (the region is exact now), and `WALL_TOUCH = 1e-5` mm (a point this near to a wall is on the
   wall: the field has no g on a wall edge itself). Both are mine; no file
   gives a number.
3. `LEAST = 1e-3` mm (`hairpin/fit.rs`): the least radius of the front behind;
   a smaller one is "no parallel curve here". The stroke does not use it.
4. The wall stop is measured from each clearing boundary (Readings): if the
   maintainer wants the island only, the outer wall start needs another rule.
5. The count of the strokes of control 4: 82 and no shortened turn-back
   against 80 and 2 of design 6.4. Where do the two shortened strokes of the
   design come from? A guess: the strokes near the cut locus end, where the
   branch is short. This stage moves the end of the cut back there. If 6.4 is
   to be kept, the rule of the shortening (which of the two, a shorter
   cut or a smaller turn-back, comes first) needs the maintainer.
6. A finding for b1 (not changed here): `DistanceField::g` has no value on a
   wall edge itself, and on a shadow ray (a joint of two pieces of a front)
   it can give a larger value (front 10 of control 4, the point
   (-8.287, -13.150): 48.26 for rho 37.6), because no root sees a point that
   a path grazes. The stage checks g at the middle of a cell for that reason;
   a fix of `walls::g` (a tolerance in `visible`) is a b1 change.

7. `uncut_limit` = 4 wall stops (13.2 mm at the step 1.6): the most length of
   a front branch that its stroke may leave uncut (`HairpinInput::uncut_limit`,
   refusal `HAIRPIN_UNCUT`). No file gives a number; the design says only that
   the new material of each stroke is at most the step. Control 4 and the
   diamond leave at most 10.0 mm, the defect of finding 1 left 13.5 mm or
   more. I took a refusal and not a note (the stricter option). Is 13.2 the
   right limit, and should a gap be reported with a note instead of a
   refusal? No pocket of the laws reaches the refusal through the public
   input; a unit test of `hairpin/fit.rs` forces it (a start 14 mm into a
   front), and the laws pin the measure on control 4 and the diamond.
8. Review finding 3 (should fix): a stroke without room refuses the whole
   plan, and this happens for most simple pockets. After the fix of finding 1
   it is 4 of the 8 plans of a square, a rectangle, a long rectangle and a
   diamond (the first front 12.0 and 13.1, step 1.6): the first front 12.0
   plans, 13.1 gives `HAIRPIN_NO_ROOM` (the stroke at the short front, the
   last sliver of a front at a wall or a corner, has no cut for which a
   turn-back of the list fits). The refusal is safe, and design 4.3 asks for
   it; the laws use only control 4, the diamond and a slot. Should the
   stage plan such a sliver (a smaller turn-back than the list, or no turn
   for a front part shorter than the diameter), or does the planner take
   another strategy for a pocket with straight walls? Needs the maintainer.

9. The limit of the new material (review 6422323311). The fronts that stay
   uncut add up from front to front, and a limit on the uncut length of one
   front does not see that. The rule now reads each point of each move: its
   distance to the nearest path cut before it (the strokes of the earlier
   fronts, the earlier moves of the stroke) is at most 1.25 steps (2.0 mm at
   the step 1.6) for a cut and a return (`HairpinInput::depth_limit`), and at
   most 2 steps (3.2 mm) for a turn-back and a biarc
   (`turn_depth_limit`). More is refused by name (`HAIRPIN_LOAD`, design 4.3
   `LOAD_OVER`), after the other diameters and the start of the branch. The
   design gives no number. Measured before the rule: a cut of control 4 takes
   at most 1.66 mm, of the diamond 1.81, of pockets without the defect 1.80;
   the defect takes 5.8 to 6.6. The half circles go farther by their shape
   (turn up to 2.48 mm, biarc up to 2.92 mm on control 4 and the diamond), so
   one limit of 1.25 steps would refuse control 4; 2 steps is the least round
   number above the healthy plans. Refused now: a round pocket R50 with a pin
   R3 (a biarc of 3.65 mm) or R4 (a cut of 6.6 mm), planned from (28, 0) with
   the first front 12. The first front is not read (the entry is before it),
   and the strokes of one front do not count for each other. Are 1.25 and 2
   steps the right limits, or should a turn-back or a biarc above the step be
   refused too (that needs other half circles than the design gives)?

**Not covered.** The controls 2 and 3 (the T pocket): the fronts there are
not run. More than two branches in a front. A branch whose front is a closed
curve (the diamond runs it for the first front). Conventional milling (the
direction). The material reading of the load (`LOAD_OVER`). The time: the
stage takes about 3 to 9 s for control 4 in a debug test; the release figure
is in the PR body.

**Cost to change later.** Low. One module (`crates/pathkernel/src/hairpin/`)
and its laws; no caller.
