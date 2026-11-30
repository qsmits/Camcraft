## #4553 - Exact circle rings are checked for containment

**Decided.** `circle_rings` (`crates/pathkernel/src/guide/helix.rs`) checks
each emitted ring against the cutter-centre area grown by the tolerance and
the arc sagitta (`tol + ARC_SAG`), the same margin as the helix check. It
clips each carrier polygon exactly against the grown area
(`Region::clip_ring`, as `full_width` does). A ring is accepted only when
no stretch of it is outside. A ring that leaves the area is refused with
the new named reason `RING_OUTSIDE`, at a point of the first stretch
outside. The check runs before the coverage guard (`judge`).

**Why.** `fits()` reads only the points of the area, and `judge` reads
only the uncut area. A small area near the circle (a 0.01 mm square at
(10, 0) for the circle (0, 0) r 10) passed the two, and the planner emitted
a full ring that cuts the wall. The issue asks for a containment check
apart from coverage. A check of the output closes the whole class of
"the ring leaves the area", not only the small-area case.

**Dropped.**
- A check of samples only (each carrier vertex and each chord midpoint).
  The pre-review found that a chord can cross the excluded area between
  two samples, at a round corner tip of the grown area: up to
  `rho * tol / (4 r)` past the margin (0.125 mm for rho 50, r 1, tol
  0.01). The exact clip has no sample bound. The pin
  `a_ring_chord_through_a_gap_between_its_samples_is_refused` is red with
  the sample check and green with the clip.
- A stricter `fits()` (an area test of the loop against the disc). It
  closes only the input cases that we can name. The output check also
  holds when a later change makes `fits()` weaker.
- Reuse of `CIRCLE_NOT_REGION` for the new refusal. A separate reason
  tells the user that the tool would cut the wall, as `HELIX_OUTSIDE` does.
- A base on `side/path-kernel`. On 2026-11-29 the guide stage
  (`crates/pathkernel/src/guide`) is the same on `main` and on the side
  branch. The fix goes to `main` with `Fixes #4553`, and the next
  sync takes it to the side branch.

**Cost to change.** Low: one private function and one refusal constant.
