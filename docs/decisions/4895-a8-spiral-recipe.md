## #4895 - Step a8: the recipe of 2D Adaptive (Spiral) on the path kernel

**Decided.**

- Step a8 is row a8 of section 7.2 of `docs/design/path-kernel-k0-rev3.md`:
  "none: the recipe of 2D Adaptive (Spiral) and 2D Pocket (Adaptive)", laws
  control 1 and control 2. It is one new module,
  `crates/pathkernel/src/recipe_spiral.rs` (with `recipe_spiral/carry.rs`),
  and one new law, `crates/pathkernel/tests/laws/spiral_recipe.rs`. No
  shared stage changes (7.5: "A recipe PR changes no shared stage"); no
  a1 to a7 API changes.
- **One recipe.** 2D Pocket (Adaptive) was retired and migrated to 2D
  Adaptive (Spiral) (`crates/app/src/project/pocket_adaptive_migrate.rs`), so
  the row has one recipe: `recipe_spiral::spiral_recipe(&SpiralRecipe)`.
- **The chain** (2.2, "Morphing spiral"): the inputs are checked first, then
  region (1) at the leave and at leave 0 (the laps), seed (6s), boundary
  field (1a) and its strategy result (2.4), morphing spiral (2), helix entry
  (6), load limit (3), finish (7), and the fit (8) of each lead in, lap and
  lead out. The recipe has no geometry of its own; it builds three things
  from the stage outputs, each named in a decision before it:
  - the first cut that the entry stage reads: from the spiral start along
    the counter-clockwise tangent of the flat circle there. The entry stage
    centres its helix on the normal of that tangent, so the helix is
    centred on S. The recipe checks it: a helix whose arcs are not all
    centred on S (within `KERNEL_TOL`), or an entry that is not a helix, is
    `RECIPE_ENTRY_OFF_SEED`.
  - the stock that the load stage reads: the given stock less the disc of
    the helix radius plus the reach of the flat bottom of the tool (radius
    less corner radius) about S. A bull nose clears more than that disc, so
    the reading is high, never low (as in `4895-a5-load-limit.md`).
  - the swept region of the finish: the disc of the closing lap of the
    spiral (`4895-a6-leave-finish.md`, "for the spiral: the disc of its
    closing lap"). A failed build is `RECIPE_GEOMETRY`.
- **Each verdict carried.** The output is `Verdict<SpiralPlan>`: the seed,
  the field, the spiral, the entry, the load reading, the finish and the
  arcs of each lap. Each note and fallback of a stage is kept; an
  incomplete stage makes the plan incomplete with its gaps (the fallbacks
  then become notes, so none is lost). A refusal of any stage refuses the
  recipe (`RecipeRefusal`): the stage and the name of that stage's refusal,
  and the full text of that stage (with the reading and the bound where the
  stage gives them). A fit refusal names the run: "the fit of the lap of
  finish lap 1: ...".
- **Strategy result.** A field that a spiral cannot cover (`FIELD_JUMP`,
  `SPIRAL_NOT_STAR`) refuses at stage `Boundary` with that name and a fix
  that names the next strategy (2.3). The fronts are milestone b (b5), so
  there is no fallback in a8: a fallback to a strategy that does not exist
  would be a silent change.
- **The flag: default off.** The recipe runs only when its input says
  `PlannerEngine::New` (the value of `CAMCRAFT_PLANNER`, parsed by
  `engine_from_switch`). The default, `Old`, refuses by name
  (`RECIPE_PLANNER_OLD`). No caller outside the kernel laws runs it: the app
  is not changed. Under `CAMCRAFT_PLANNER=new` or Settings v2 the app still
  refuses 2D Adaptive by name (`check_engine`, `check_choice`), as on main.
  The old planner stays the default and runs each operation as before; no
  default flips; posting stays held (the recipe output is not a
  `plan::Plan`, and no converter reads it).
- **The step check of 5.4** ("recipe: the step is above 0 and at most the
  tool diameter") refuses at stage `Recipe` with the shared name
  `guide::STEP_ABOVE_DIAMETER`. A step that is not finite or not above 0 is
  refused by the spiral input (`BAD_SPIRAL_INPUT`), which the recipe checks
  first.
- **Inputs with no number in a file are required inputs of the recipe**,
  and the law gives them: the spiral start angle (`4895-a4-spiral-guide.md`:
  "the a8 recipe sets the real value"; no rule is written; the laws give 0
  for control 1 and 90 deg for control 2, the a1 measurements), the corner
  round (design 3.2 gives 2 for control 2 only), the tolerance (the laws
  give 0.001, the law tolerance of 4.1), the lead in (kind, radius, sweep),
  the radius and the lift of the lead out (design 6: R5, lift 0.5 for
  controls 1 to 3), the overlap, the entry stage (heights, lead arc, chord
  tolerance) and the stock.
- **Design numbers used as facts:** the 3600 rays of the field
  (`SPIRAL_RAYS`, design 4.1), no cap for the unconfined spiral (design 3.2:
  "none (1, 2)"; the cap 2.5 x D of Q10 is for the confined opening of the
  fronts), the clearing inside the pocket (`MaterialSide::Inside`).

**Readings (release, head of this PR).**

- Control 1: 12 turns, step per turn 1.48333 (17.8 / 12); load reading
  1.49770 with the resolution 0.04781 (limit 1.6 x 1.05); rest 0.20000
  (overlap 0) and 0.20012 (overlap 1), kept 0.19999; the lap is 3 G3 arcs;
  the lead out one G3 arc of 17.35 deg rising by 0.5. The same for each lead
  in sweep (15, 45, 90 deg).
- Control 2: each stage up to the finish passes; the fit refuses the T lap
  by name, `FIT_NOT_REACHED` at X0 Y46 (the straight top wall of the bar),
  for each lead in sweep. The recipe carries it.
- Control 4 (the fronts of milestone b): refused at the boundary field,
  `FIELD_JUMP`, with the fix that names the fronts.

**Waits for the maintainer.** The PR stays a draft until his answer. Each
number is set to its recommended value on this head.

1. The lead out sweep, 17.35 deg (`finish::LEAD_OUT_SWEEP`; number 2 of
   `4895-a6-leave-finish.md`), set by the recipe for every pocket. It is
   the measured value of control 1; control 2 runs with it too. Pinned by
   `spiral_recipe_control_1_runs_each_stage_end_to_end_within_its_bound`
   (the lead out arc sweeps 17.35 deg). Dropped: a recipe input (no file
   gives a value for other pockets).
2. The lower leave margin, `LEAVE_LOW_MARGIN = ARC_TOL + LEAVE_LOW_TOL`
   (0.0055; number 1 of `4895-a6-leave-finish.md`): the recipe does not set
   it; the finish stage reads it. Control 1 keeps 0.19999 against the bound
   0.1945.
3. The entry chord tolerance 0.005 (`fit::FIT_TOL`) in the laws: the
   recommendation of `4895-a7-converter-entry-arcs.md` ("have the recipes
   sample entries at the fit tolerance 0.005"). It is an input of the
   recipe (the entry stage), not a constant; the recipe does not refuse a
   larger one, since no converter reads its output yet.
4. The lift 0 of control 4 (number 3 of `4895-a6-leave-finish.md`): not
   used in a8; control 4 is planned by the fronts (b5).
5. Question (open, `4895-a7-fit-round-runs.md` number 3): the split of a lap
   with straight walls into round and straight runs. Not fixed here: the
   recipe gives the whole lap to the fit, which refuses the T lap of control
   2 by name, and the recipe carries that refusal. The fit's fix text
   ("sample the round curve finer") does not name the straight wall; that
   text is a7's.
6. The app wiring of step 2 of **Path kernel on main** (an own runtime
   setting name for the operation, the "experimental" mark, posting refused
   on app, script, CLI and MCP). Not in this PR: it would change the app's
   refusal of 2D Adaptive under `CAMCRAFT_PLANNER=new` and Settings v2,
   which this step keeps as on main. Recommended: its own issue after the
   control 2 question (5), so that the operation is not offered while its
   control 2 is refused.

**Dropped.**

- Returning a `plan::Plan`: `plan::Step` has no finish step and the
  converter does not read the fit (a7). A plan step for the finish is a
  converter issue of its own.
- The spiral's own first move as the first cut of the entry: the spiral
  grows outward from its first point, so it leaves the flat circle off the
  circle's tangent, and a helix tangent to that move would not be centred
  on S (mutation M6 of the PR turns control 1 red with
  `RECIPE_ENTRY_OFF_SEED`). The joint of the flat circle and the spiral
  keeps that small break; it is reported here and not smoothed (no stage of
  a1 to a7 smooths it).
- A cap for the spiral, a fallback to the fronts, a default for any lead
  value, a corner round constant: no file gives them for a8.

**Not covered.**

- The spiral itself stays chords (3600 a turn); the fit of a7 takes round
  runs only (the leads and laps). The G-code hygiene of design 6 ("G2/G3 for
  curved cuts") is not reached for the spiral in milestone a.
- The floor checks of design 6 ("no uncut floor") and the gouge check run
  in the comparison harness of `camcraft-app`, which needs the app wiring.
- The seed rule (Q9): the laws pick S, as design 6 says.

**Cost to change later.** Low. Two files and one law; no caller. A change
of a stage moves the recipe readings, which the law pins.
