## #4895 - Step a9: the recipe of 2D Contour on the path kernel

**Decided.**

- Step a9 is row a9 of section 7.2 of `docs/design/path-kernel-k0-rev3.md`:
  "none: the recipe of 2D Contour (finish stage only)", laws "the Contour
  laws". One new module, `crates/pathkernel/src/recipe_contour.rs` (with
  `recipe_contour/carry.rs`), and one new law file,
  `crates/pathkernel/tests/laws/contour_recipe.rs`. No shared stage changes
  (7.5: "A recipe PR changes no shared stage"); no a1 to a8 interface
  changes. The maintainer's word (the ANSWER of the maintainer session,
  2026-12-18): take a9 as a draft on #7591 (a8) with a6 finish under it,
  default OFF, new numbers wait for the maintainer.
- **The chain** (4.5: "2D Contour uses this stage alone (one lap for each
  level)"): the inputs are checked first, then region (1) at leave 0 (the
  laps), the finish stage (7), and the fit (8) of each lead in, lap and lead
  out. No seed, boundary field, guide, entry helix or load stage: the
  contour clears nothing. The level ladder stays outside the kernel: one
  call is one level (1.2).
- **The Contour laws.** The design names no Contour control and no Contour
  law of its own, so the laws are the finish laws of 4.5 and the fit laws of
  4.6, read on the recipe (nine tests, `contour_recipe_*`): one lap for each
  wall loop, the outer wall first and CCW, an island after it and CW, 720 of
  720 boundary samples, tangent leads within 1 deg, the lead out R5 with
  the lift, the lead out arc of `LEAD_OUT_SWEEP` (these through
  `finish_lap::check_laps`); each round run as arcs within 0.005 and no line
  on a round wall (through `arc_fit::check`); no clearing stage in the plan;
  and a refusal of a stage carried by name.
- **The passes that cleared the stock are an input.** `a6` says: "a9 must
  give the region that its own passes or the air clear" (the finish refuses
  with no cuts: `FINISH_UNCLEARED`). The recipe takes them as
  `ContourCleared` (the tool-centre cuts, the swept region, the convex
  corner places of the clearing) and judges the lap against them with the
  finish stage's bounds. It builds no pass of its own: a pass that the recipe
  made and judged itself would prove nothing. A lap that cannot be judged is
  refused by name, never passed:
  - no pass at all, or a pass that left more than the leave: `FINISH_UNCLEARED`
    with the reading and the bound;
  - a pass on the wall itself (leave 0): the finish refuses it
    (`FINISH_UNCLEARED`, the cut is on the lap, not in cleared material);
  - a sharp inside corner cleared by plain offset loops with no convex
    corner place: the rest at the corner is `leave * sqrt 2` (0.2828 for
    0.2), above the bound 0.205, `FINISH_UNCLEARED`. A corner needs the place
    of the clearing (design 5.3), which the caller gives.
- **Each verdict carried.** The output is `Verdict<ContourPlan>`: the finish
  and the arcs of each lap. Notes, fallbacks and gaps of a stage are kept; a
  refusal of a stage refuses the recipe (`ContourRefusal`): the stage, the
  name, and the full text (with the reading and the bound). A fit refusal
  names the run: "the fit of the lap of contour lap 1: ...". `ContourRefusal`
  and its `Carry` are a copy of a8's (`recipe_spiral/carry.rs`) with the
  finish and fit refusals only.
- **The flag: default off.** The recipe runs only on `PlannerEngine::New`
  (`CAMCRAFT_PLANNER=new`). The default, `Old`, refuses by name
  (`RECIPE_CONTOUR_OLD`). No caller outside the kernel laws runs it; the app
  is not changed, no default flips, posting stays held (the output is not a
  `plan::Plan`: `plan::Step` has no finish step and no converter reads the
  fit). The old planner's output and each default operation cannot move.
- **Inside walls only.** `MaterialSide::Outside` is refused by name
  (`RECIPE_CONTOUR_OUTSIDE`). The finish stage lays its laps with the
  interior of the tool-centre area on the left (outer CCW, island CW); for an
  outside contour the part is a hole of that area and the lap would run
  clockwise round it, the wrong way for climb with M3. A direction rule for
  it is a design decision (question 4 below).
- **Design numbers used as facts, carried as in a8:** the lead out sweep
  `finish::LEAD_OUT_SWEEP` (set by the recipe, as a8 does), the R5 and lift of
  the leads (design 6, controls 1 to 3), each as an input of the recipe.

**Dropped.**

- A rough lap built by the recipe at the leave (as `loop_clearing` of the
  laws): the recipe would judge its own pass; and the sharp corner of the
  offset loops fails the bound (above).
- Widening the visibility of a8's `Carry` (`recipe_spiral/carry.rs`, `pub(super)`)
  to share it: it touches a8's files, which are another PR. The copy is
  about 100 lines; merging the two later is a refactor of its own.
- A helix entry or a plunge of the recipe: the finish stage gives the plunge
  point for a lap whose lead in starts in the swept region
  (`FinishLap::plunge`); a ramp or a helix of a contour is not designed.
- An outside contour; a default for any lead value; a Contour control file
  (none exists).

**Waits for the maintainer.** The PR is a draft. a6's three numbers, a7's open
questions and a8's numbers stay open and are carried as they are, not settled
here: the lower leave margin `LEAVE_LOW_MARGIN` 0.0055, the lead out sweep
17.35 deg (used here as in a8), the lift 0 of control 4 (not used); a7's
`MAX_ARC_SWEEP`, `MAX_FIT_ARCS` and the split of a lap with straight walls
into round and straight runs; a8's entry chord tolerance and app wiring.

New in a9 (each a question, no number is set by a9):

1. What the passes before a Contour lap are, for the operation. The recipe
   takes them as an input. Recommended: the caller (the later app wiring)
   gives the roughing passes of the level, or none for a leave 0 contour on
   clean air, which needs a rule for "air clears" in the finish stage (a stage
   change, its own issue). Today a leave 0 contour with no pass is refused.
   Update after the a6 blocker fix (`3edb81487`, merged into this branch): a
   leave 0 contour whose clearing lies ON the wall is no longer refused at the
   finish. The old refusal was an accident of the half-open boundary rule of
   `Region::contains` (`geo2d.rs:253-258`); the cut containment now uses the
   lap area grown by the plan tolerance. The straight wall is now refused at
   the fit (`FIT_NOT_REACHED`), so its law names the Fit stage. A ROUND wall
   at stock 0 with only the wall loops as clearing is accepted by the whole
   recipe (probed: `Ok`). It is not a gouge: the accepted clearing IS the
   finished contour. Question for the maintainer (none blocks review): a
   stricter a6 rule later, which with `leave <= tol` refuses a cut within
   `tol` of a lap loop as `FINISH_UNCLEARED`.
2. The straight-walled lap. The fit refuses a lap with straight walls
   (`FIT_NOT_REACHED`, a7 question 3). Most contours have straight walls, so
   2D Contour runs end to end only on round walls until that split is decided.
   The recipe carries the refusal (law, with a T pocket), and does not guess.
3. The sharp inside corner (above): a plain offset clearing is refused at the
   corner. Recommended: the clearing passes name their convex corner places
   (5.3), as the spiral does.
4. The outside contour: its climb direction and its leads (they lie in the
   stock band, not in cleared material, so the finish's "in cleared
   material" rule would not hold). Recommended: its own issue after the
   finish stage reads material, not clearing cuts.

**Not covered.**

- The floor checks and the gouge check run in the comparison harness of
  `camcraft-app`, which needs the app wiring (step 2 of **Path kernel on
  main**; not in this PR).
- A Contour with several depth levels: the ladder is outside the kernel.
- No G-code is posted.

**Cost to change later.** Low. Two files and one law; no caller. A change of
a stage moves the recipe readings, which the laws pin.
