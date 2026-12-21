## #4895 - Step b2: the branch order and the cut locus ends (order 4)

**Decided.**

- Step b2 is row b2 of section 7.3 of `docs/design/path-kernel-k0-rev3.md`:
  "order (4): the branch order and the cut locus ends", law
  `branch_order`. The stage is `order::branch_order(&DistanceField)`
  (`crates/pathkernel/src/order/branch.rs`); it returns
  `Verdict<BranchOrder>` (done) or a refusal of stage `Order`. No `Stage`
  value is added, no a1 to a8 or b1 interface changes, nothing calls it
  (the hairpin b3, the link b4 and the recipe b5 take it). Behind
  `CAMCRAFT_PLANNER`; no default changes; posting stays held.
- The order is made for each front. `FrontOrder::ranked()` lists the
  branches of the front, branch A first. The rule is Q17
  (`4895-branch-order.md`): the wider passage first; at the same width
  the start nearer to S; then the lower polar angle about S (in 0 .. 2 pi);
  then the lower index (so the order is always total and pure).
- The cut locus ends: each `End::CutLocus` end of a branch meets exactly
  one other end at one point (within `KERNEL_TOL`); the pair is one
  `CutEnd { at, front, ranks }` with the ranks (A = 0) of the two
  branches. Control 4: 11 ends, each `[0, 1]`, on the line from S through
  the pin centre, the same points as `DistanceField::cut_points`.
- Refusal by name, stage `Order`: `CUT_END_UNPAIRED` (a cut locus end that
  does not meet exactly one other end). b1 never makes one from a region;
  a unit law in `order/branch.rs` forces it by data.

**Readings of the design (the smaller reading each time).**

- "The width of the passage" is not defined as a number in 4.2. Reading:
  the width of a branch is the straight distance between its two ends (0
  for a closed branch). On control 4 this is 27 .. 31 over the pin and 32
  .. 45 under it on the fronts that end on two walls, and under > over on
  each of the 41 fronts (also at the cut locus: 8.4 against 5.6 at 84.0).
  So branch A is under the pin on each front, as design 6.4 says.
  Dropped: the gap along the axis through the pin centre (40 and 30 of
  6.4): it is a property of the pocket and not of the branch, and it needs
  the walls, which the field does not give out.
- The side is not followed from front to front: the order is made on each
  front. The check that A is the same side on each front is a law of
  control 4, not a rule of the stage. Dropped: a tracking of the sides
  (the match of a branch with the branch of the front before): it is much
  more code (splits and merges) for no gain on control 4.
- "The branch whose first stroke starts closer to S": there is no stroke
  yet (hairpin, b3). Reading: the start of a branch is its end that is not
  at the cut locus (the nearer to S of them if both are not). A branch
  that starts at the cut locus point would give the two mirror sides the
  same start and a polar angle that is only rounding.

**Waits for the maintainer.**

1. `TIE_TOL = ARC_TOL` (5 um, `camcraft_geometry::geo2d::ARC_TOL`, an
   existing number): two widths, or two distances to S, within it are
   equal (Q17 says "within the tolerance" and gives no number). Option 0.001
   (the tolerance of the law `distance_field`) was dropped: two mirror
   sides of a flattened wall differ by up to 0.0014 in the law (the
   square pocket with a square island), more than 0.001.
2. The width of a branch is the chord between its ends (see Readings).
   If the maintainer wants the passage along the axis of the island, the
   stage needs the walls from b1 (a change of `DistanceField`).
3. The lift between the branches (design 4.2: "the tool lifts, moves to
   cleared material behind the first front of branch B, plunges") is NOT
   in this stage: it is the link rule (b4); this stage only says which
   branch is first. No number for the lift is taken here.
4. Design 6.4 says the branches end "at the cut locus (rho 84.0)"; the
   field has 41 fronts to 85.6 (`4895-b1-distance-field.md`, question 2).
   This stage orders the fronts that the field has (the ends of the fronts
   85.6 included) and takes no side of the question: rho 84.0 against the
   largest g of 86.738 stays with b1/b5. In the field, the cut locus end
   exists from rho 69.6 (11 fronts, 69.6 .. 85.6, i.e. rho 69.6 and above).

**Not covered.** More than two branches in a front (the rule ranks them
all; no law runs it); an island that does not touch the outer wall (the
cut ends are then not at a wall; not run). The sides are not followed from
front to front.

**Cost to change later.** Low. One module and its laws; no caller.
