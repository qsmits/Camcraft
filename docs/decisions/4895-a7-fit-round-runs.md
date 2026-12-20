## #4895 - Step a7: the fit stage turns proved round runs into arcs within 0.005 (#7438)

**Decided.**

- This step adds the fit stage (stage 8 of design
  `docs/design/path-kernel-k0-rev3.md` 4.6) to `camcraft-pathkernel`:
  `Stage::Fit`, the refusals `FIT_NOT_REACHED` and `FIT_CHORD` (and
  `BAD_FIT_INPUT` for input that is not valid), and the law `arc_fit`. It
  is one new module (`crates/pathkernel/src/fit.rs`, `fit/arc.rs`) and one
  new value of `Stage`. No other kernel stage and no converter code changes.
  It stacks on the converter step of a7 (#7579), which writes the entry arcs.
- **Scope: one round run.** `fit::fit_round(&[(Point2, depth)])` takes one
  run of proved chords that the stage which made it proved round: the lead
  in (a tangent arc or an S-lead), the closing lap of a round wall, and the
  lead out (with its rise), each from the finish stage of a6. It returns
  arcs (`FitArc`: ends, centre, radius, signed sweep, depth linear in the
  sweep) from the first point to the last, or a refusal by name. A round run
  keeps no chord.
- **The bound is exact, not sampled.** Each arc is the circle through the
  first, middle and last points of its part of the run. For each chord of
  the part: the sagitta `r (1 - cos(d / 2))` of its sweep, plus the worse
  radial error of its ends, plus the worse depth error of its ends (depth
  linear in the sweep), is at most `FIT_TOL` = 0.005. This is the bound of
  the converter's entry check 1 (`4895-a7-converter-entry-arcs.md`, with its
  numeric check of the sagitta peak for a chord of at most a half turn); the
  sweep cap below keeps every chord within a half turn. The fit is then
  never farther than 0.005 from the proved chords. The law measures the
  same thing by samples (4.6: "Hausdorff, sampled at 0.05 mm and at each arc
  end", both ways, and the depth at each point): that check is sampled.
- **Greedy arcs.** Each arc is as long as the bound and the sweep cap allow
  (a doubling, then a halving search over the point count: `O(n log n)`
  tries, no hang on a long run). A last arc needs three points: when one
  chord would be left, the arc before it ends one point earlier.
- **Joints.** Arcs meet at points of the run. Where the run turns by less
  than 1 deg at a joint (smooth: design 4.6 and the tolerance rows of 6), the
  two arcs must meet within 1 deg. When they would not, the arc before ends
  one point earlier, then one more, while it keeps three points: a greedy
  arc can run a few points past the turn of an S-lead within the tolerance,
  and only its true end meets the next arc tangent (control 2). When no end
  serves, `FIT_NOT_REACHED`. Three points in one line do not stop the search
  for a longer arc (a lap of the region can hold two chords in one line).
  The substituted arc is checked at its own start too: it is the circle
  through the first, middle and last points of a shorter part, so its
  tangent at the start differs from the one that was accepted when the arc
  before was pushed (review of #7582; law
  `arc_fit_the_step_back_arc_meets_the_arc_before_it_within_a_degree_or_the_run_is_refused`).
  The step-back goes one arc back only. A run of three or more tangent arcs
  can thus be refused although an exact smooth fit exists: a greedy arc runs
  on past the end of its circle within 0.005, so the next arc starts inside
  the next circle and its tangent is off by more than 1 deg. The refusal
  is `FIT_NOT_REACHED` ("sample the curve finer"), which is safe, but its
  fix text does not help for such a run (see the question at the end).
- **Refusals, with their causes.**
  - `FIT_NOT_REACHED`: a part of three points has no arc within 0.005 (fix:
    sample finer); the run needs more than `MAX_FIT_ARCS` arcs (fix: the arc
    count); a smooth joint would break (fix: sample finer). The fix text
    names the cause.
  - `FIT_CHORD` (4.6: "a round wall would get line moves"): a round run of
    one chord, or a part of three points in one line (or with its centre
    beyond 1e12), so that a line move would be needed.
  - `BAD_FIT_INPUT`: fewer than two points, a coordinate or depth that is
    not finite or above 1e12 in size, or two neighbour points the same
    (within `KERNEL_TOL`). No text holds a number that is not finite.

**Why.** Design 4.6 asks for the fit stage with these refusals and this
tolerance; the maintainer's session asked for it as a draft stacked on a7.
The finish stage of a6 writes its leads and laps as chords 0.5 deg apart
(`4895-a6-leave-finish.md`); the fit turns them back into arcs.

**Old planner and default.** No caller outside the kernel laws: the finish
stage is not yet in the plan (`plan::Step` has no finish step), and the
converter does not read the fit. The old planner's output and each default
operation cannot move. No default flip; posting of the kernel route stays
held.

**Dropped.**

- Biarcs (4.6, Bolton 1975, Meek and Walton 1995). No stage of a1 to a7
  makes a curve that is not a circle: the leads and the round laps are
  circles, and the joint check refuses where tangent arcs are not reached.
  Biarcs come with the stage that makes involutes and hairpin joins
  (milestone b, 4.2 and 4.3), which knows the end tangents exactly. A biarc
  from tangents estimated from samples would be a sampled answer.
- A lap with straight walls and rounds (control 2, the T): the region keeps
  only polylines, so the fit cannot tell a straight wall from a round one by
  its points without a new rule of its own. Such a lap is refused by name
  (the law shows it). The split of a lap into straight and round runs needs
  the region or the recipe to name them (a8 or a later stage issue).
- Fitting against the exact curves of the stages (4.6 inputs "the plan with
  exact curves"): the finish keeps chords only, and an API change of a6 is
  outside this step. The bound is to the proved chords, as in the converter
  step (`4895-a7-converter-entry-arcs.md`).
- Writing the fit arcs as G2/G3 in the converter: the converter reads only
  the plan, and the plan has no finish step yet. That is a converter issue
  of its own (4.6: "If the converter needs a change, that change is its own
  issue").
- The arc floor of `camcraft-cl` (0.001): the converter refuses an arc that
  the path would write as a line (`ENTRY_ARC_CHORD`); the kernel has no such
  floor of its own.
- Sampling the fit error in the stage: the exact bound needs no sample
  count, which would be unbounded for a large radius.

**Readings.** On controls 1 and 4 the closing lap (360 deg, plus the
overlap) is three arcs or fewer of at most a half turn each; it starts at
the middle of a chord, so it is not the two 180 deg arcs of the measured
reference. The lead out of control 1 is one G3 arc of 17.35 deg rising by
the lift. The S-lead of control 2 is two arcs (G2, then G3).

**Waits for the maintainer.**

1. `MAX_ARC_SWEEP` = pi (one arc sweeps at most a half turn). Recommended:
   the entry arcs of a1 are half turns and the converter caps a chord at a
   half turn; a full circle in one G2/G3 is read differently by controls.
   Pinned by `arc_fit_an_arc_above_a_half_turn_is_cut_at_most_at_the_half_turn`.
2. `MAX_FIT_ARCS` = 1024 (the arc count bound of 4.6, which names no
   value). Recommended as a bound that no round run of a1 to a7 comes near
   (a lap is three arcs), so that a curve that needs more is refused rather
   than written as a cloud of short arcs. Pinned by
   `arc_fit_the_arc_count_bound_holds_at_1024_and_refuses_at_1025`.
3. Question: the split of a lap with straight walls into round and straight
   runs (dropped above). Recommended: the recipe (a8) passes the round runs
   by the region's own corners and rounds, and straight runs go to G1.

`FIT_TOL` (0.005), the joint break (1 deg) and the coordinate range (1e12)
are the design's and the earlier steps' numbers, not new ones.

**Cost to change later.** The bound, the search and the refusals are in two
files (`fit.rs`, `fit/arc.rs`); a biarc path would be one more `Try` result.

**Question for the maintainer (wait for the maintainer).** With the joint
check at the start of the step-back arc, exact smooth chains of 5 tangent
arcs (R0.5 to R50, chords of 0.5 deg, the review's sample) are accepted
13166 times of 16763; the rest is refused, although an exact tangent fit
exists (numbers of the review of #7582, not measured here). Before the
check, 3748 of the 16763 were accepted with a smooth joint that broke by
1 deg or more (worst 7.4 deg), which is the defect. Options: (a) accept the
refusal as it is (recommended for this step: correct or refused by name; no
new number); (b) a later step with a tangent-continuous fit (a deeper
step-back, or an arc that is fixed to the tangent of the arc before); (c) a
better fix text for this cause. Until he decides, the tolerance
`JOINT_BREAK` of 1 deg is not widened.
