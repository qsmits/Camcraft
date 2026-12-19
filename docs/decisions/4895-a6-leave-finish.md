## #4895 - Step a6: the leave bounds and the finish stage (stage 7)

**Decided.**

- Step a6 is row a6 of section 7.2 of `docs/design/path-kernel-k0-rev3.md`:
  "finish (7): new stage (4.5)", law `finish_lap`. The stage function is
  `finish::finish(lap, swept, cuts, places, input)`:
  - `lap`: the cutter-centre area at leave 0 (the pocket less the tool
    radius). Its loops are the laps.
  - `swept`: "the region cleared by the clearing plan" of 4.5, as the area
    that the clearing tool centre swept (for the spiral: the disc of its
    closing lap).
  - `cuts`: the clearing cuts as tool-centre polylines at depth, in cut
    order (the input of `load_limit`, a5).
  - `places`: the convex corner places of the clearing
    (`CornerPlace`, a3; `4895-convex-corner-place.md`).
  - `input`: the leave, the plan tolerance, the lead in (kind, radius,
    sweep), the lead out (radius, sweep, lift) and the overlap.

  It returns `Verdict<Finish>` (the laps in cut order and the readings) or
  a `FinishRefusal` (the named refusal with its place, and for a reading the
  reading and its bound). No other stage changes, and no recipe calls it
  yet (a8, a9 do). The kernel stays behind `CAMCRAFT_PLANNER`; no default
  changes.
- The laps follow the loops of the cutter-centre area, which have their
  interior on the left: the outer wall counter-clockwise and an island
  clockwise (climb with M3, 4.5). Conventional milling is not in milestone
  a; the stage has no direction input.
- The order of the laps: the outer laps first, then the islands, in the
  order of the region. Control 4 lists "outer wall R46 CCW; pin R19 CW" in
  that order; 4.5 names "the order of the laps" as an output but gives no
  rule.
- The start of a lap: the middle of the edge nearest to where the tool
  comes from (the end of the clearing, then the end of the lap before)
  where both leads fit. The middle of an edge has one direction, so the
  lead into it is tangent. With no fit on any edge the lap is
  `FINISH_NO_LEAD`.
- The leads (`4895-finish-leads.md`): a tangent arc, or an S-lead (two
  tangent arcs of the same radius and sweep, of opposite turn). The arc that
  meets the lap turns left (G3), to the cleared side. The lead out is a
  tangent arc that turns left (G3) and rises from the floor by the lift in
  proportion to its angle, so that it ends at the lift (4.5 "the lift of the
  lead-out"; 6.1 "G3 R5, lift 0.5"). The points of an arc lie on the exact
  circle, at most 0.5 deg apart: two neighbour moves break by 0.5 deg, and
  the joint with the lap by 0.25 deg (below the 1 deg of the law).
- A lead fits when it stays in the cutter-centre area (grown by the
  tolerance) and meets no more than the lap may meet: the same bound as the
  lap, read the same way. A point in the swept region meets 0.
- `FinishLap::plunge` is the start of the lead in when that start is in
  the swept region: "a plunge point in cleared material for each lap that
  cannot be reached at depth" (4.5). Otherwise it is none, and the lap is
  reached at depth from the clearing; the link stage decides.
- The leave bounds (`4895-leave-bound.md`, Q13):
  - The rest is "for each tool-centre point of the lap, the distance to the
    region that the clearing tool centre swept": 0 in `swept`, else the
    distance to the cuts. That is the distance to `swept` when the edge of
    `swept` lies on the cuts, which the stage checks first
    (`FINISH_SWEPT_NOT_CUT`, within the tolerance). It does not trust the
    region that it is given.
  - The upper bound is read on each whole loop, the leads too, by bisection.
    The distance to a set is 1-Lipschitz, so the rest on a piece `a`-`b` is
    at most `(rest(a) + rest(b) + |ab|) / 2`. A piece is shown within its
    bound, or split. When it is shorter than the tolerance / 8 and still
    not shown within the bound, it is refused: a rest that cannot be shown
    within the bound blocks. A piece takes the corner bound only when both
    ends are in the same place and one end lies deeper in it than the piece
    is long.
  - The bound: the leave plus `FINISH_FIT_TOL` (0.005, the fit tolerance of
    4.6) outside the places. Inside a place it is the corner rest bound
    `(leave + rho_c) / sin(theta / 2) - rho_c` plus 0.005. rho_c and theta
    come from the place: its round is tangent to both walls of its vertex.
  - The lower bound is exact: the least distance between each clearing
    segment and each lap edge, at least the leave less `LEAVE_LOW_MARGIN`
    (0.0055 = `LEAVE_LOW_TOL` 0.0005 + `geo2d::ARC_TOL` 0.005; number 1
    below). A cut that starts outside the lap crossed the leave and reads
    0. Both bounds refuse as `FINISH_UNCLEARED`, as the decision names it
    ("breaks either bound"). The refusal names the reading and the bound.
- Each place must stand at a sharp corner of the lap: a lap vertex within
  the tolerance of `leave / sin(theta / 2)` from its vertex, away from the
  round. Otherwise the place is `FINISH_PLACE_NOT_A_CORNER`: a place of
  another region would widen the bound where the lap has no corner.
- Refusals, each a named `const`: `FINISH_NO_LEAD` and `FINISH_UNCLEARED`
  (4.5); `BAD_FINISH_INPUT` (stage Recipe: a value that is not finite,
  below 0, a radius or tolerance not above 0, a sweep not in (0, 180 deg],
  or above 1e12); `BAD_FINISH_CUT` (a cut or swept point that is not finite
  or above 1e12 in size); `FINISH_NOT_PLANAR`;
  `FINISH_PLACE_NOT_A_CORNER`; `FINISH_SWEPT_NOT_CUT`;
  `FINISH_OVERLAP_LONG` (an overlap as long as its loop or longer: no
  silent clamp); `FINISH_GEOMETRY` (an offset or a clip of the geometry
  failed, for example a lead past the coordinate range); `FINISH_TOO_LONG`
  (above 4 000 000 cut points or reads, the work bound of a5).
- The distances are read through a grid of cells (`finish/grid.rs`). Its
  ring search is exact, and it is bounded in cells and entries
  (`FINISH_TOO_LONG` above the bound).

**Not pinned (no number in the design or the decisions).** The stage takes
these as inputs with no default, and the law holds for each probe of the
test (sweeps 15, 45 and 90 deg; overlaps 0 and 1 mm). The a8 and a9
recipes must give them:

- the sweep of the lead in, the radius of the lead in of controls 1 and 2,
  and the shape of the S-lead (Q14 pins only the tangent);
- the overlap of the lap.

The law test uses R5 for the leads (the only lead radius of the design),
and the lift 0.5 for controls 1 and 2. The sweep of the lead out and the
lift of control 4 have recommended values (numbers 2 and 3 below).

**Three design numbers: recommended values; the maintainer decides.** The
numbers are set to their recommended values on this head; the PR is ready
for review on his order of 2026-12-19 (its body), and his answer to each
number still decides.

1. The lower leave bound margin (control 2).
   - What: option A, recommended and set. The margin below the leave
     becomes `LEAVE_LOW_MARGIN = ARC_TOL + LEAVE_LOW_TOL` (0.005 + 0.0005
     = 0.0055; the bound is 0.1945 at the leave 0.2), in
     `crates/pathkernel/src/finish/leave.rs`, re-exported by `finish`.
   - Why: the bound is read against the region that the stage receives,
     as a3's decision reads its bounds. A concave round of the clearing
     region is a chord polygon up to `ARC_TOL` nearer to the wall than the
     exact round: at the concave corners of the T pocket (control 2) the
     clearing reads kept 0.19532, below the old bound 0.1995. The change
     stays in a6's own files.
   - The bound still catches a real gouge. The law
     `finish_lap_each_clearing_cut_keeps_at_least_the_leave_less_0_0055`
     pins it both ways: a cut 0.0045 in from the leave keeps 0.1955 and
     passes; a cut 0.006 in reads 0.194 and is refused
     `FINISH_UNCLEARED` with the bound 0.1945. A mutation that drops the
     lower bound, or doubles the margin, turns that law red.
   - Dropped: option B, finer arcs (`Region::offset_fine`) or exact rounds
     at the concave corners. It changes a3 and a4, not a6, and keeps the
     clearing nearer to the exact round only; the reading of the region
     the stage receives stays the same question.
2. The sweep of the lead out.
   - What: 17.35 deg (`finish::LEAD_OUT_SWEEP`,
     `crates/pathkernel/src/finish/lead.rs`), the maintainer's measured
     value of his control 1 program. The stage still has no default: a
     recipe passes the value to `LeadOut::new`. The control 1 law uses it.
     The sweep of the lead in, the radius of the lead in and the overlap
     stay required inputs with no default (the laws run 15, 45 and 90 deg,
     and 0 and 1 mm).
   - Why: the one measured number for the lead out. With it the control 1
     reading is the leave within 0.001 (rest 0.20012, kept 0.20000); with
     a lead out of the lead-in sweep the lead reads 0.2043 there (in the
     swept disc, the distance to the closing cut, within the bound 0.205).
   - Dropped: a default in the stage (the design gives none); the sweep of
     the lead in for the lead out (no source).
3. The lift of control 4.
   - What: 0. The control 4 law runs with the lift 0 at the lead out.
   - Why: control 4 gives no lift; 0 adds no move that the control does
     not name.
   - Dropped: the lift 0.5 of controls 1 and 2 (no source for control 4).

**Review finding of #7571: no clearing cut leaves the lap area (fix on the
a6 branch).**

- Finding (BLOCKER, `finish.rs`): at a leave above 0 and at most 0.0055
  the lower bound `leave - LEAVE_LOW_MARGIN` is 0 or below. A crossing of a
  cut with a lap edge reads 0, `0 < limit` is false, and `lower` tested
  only the first point of a cut. A cut from X0 Y0 to X30 Y0 (9 mm past the
  lap R21) passed at the leaves 0.002, 0.005 and 0.0055.
- Choice: one rule that does not depend on the leave or the margin. Before
  the lower bound, each point of each cut must be in the lap area grown by
  the tolerance (the room of the leads), and each cut must stay in it
  (`inside`, no piece outside longer than `KERNEL_TOL`). A breach is
  `FINISH_UNCLEARED` with the reading 0 and the bound `max(limit, 0)`; the
  distance bound stays as it was. The three design numbers are unchanged.
- Laws: `finish_gouge.rs` (the cut through the wall at 7 leaves, two
  forms; a cut between two points of the area across an island; the
  plunge point). Mutations M17 (drop both area tests), M18 (drop the piece
  test), M20 (drop the plunge filter) and M19 (the depth test) turn them red.
- Finding (SHOULD-FIX, `leave.rs`): no law pinned the depth test of
  `Bounds::piece` (`dp.max(dq) >= len`). It is pinned by a unit test in
  `leave.rs` with a U-shaped place (both ends of a piece in the place, the
  middle in the notch). No lap of a control makes such a piece: the places
  of the controls are within one tool radius of a sliver, and a lap edge
  piece with both ends in one place stays in it. Dropped: a stage-level
  law (no input that the public API accepts reaches the case).
- Finding (SHOULD-FIX, `plunge`): the edge of `swept` is checked on the
  cuts, its interior is not. Choice: `FinishLap::plunge` is named only
  when the point is in `swept` and at most one tool radius from a cut
  (`grid.dist`); otherwise `None`, as for a point outside `swept`. The
  stage does not refuse for it: the lap and the leads do not depend on the
  plunge point, and a caller reads `None` as "no plunge point in cleared
  material". Dropped: a refusal (it would refuse laps whose leads are right
  for a clearing that the caller proved elsewhere) and a note that the
  caller proves the interior (it leaves the unsafe point to the caller).
  The control 1 and 2 plunge points (a4 spirals) are unchanged.
- Finding (NIT): the draft paragraph above and `4895-leave-bound.md` were
  out of date; both are corrected (the latter points to number 1).
- Waits for the maintainer: no new number. The tolerance `KERNEL_TOL`
  and the tool radius (reach of the plunge point) are existing values.

**Why.**

- Decision 11 and Q13: the clearing leaves exactly the leave. The finish
  shows both bounds before it cuts, and refuses by name when it cannot.
- Prime Directive: the reads are exact (the distances, the lower bound) or
  read high (the bisection bound). A rest that the stage cannot show within
  the bound is refused, never passed.
- A required input with no default does not invent a number that the
  design does not give.

**Dropped.**

- The rest as a material reading (the deepest uncut point in the tool
  disc): it needs a sampled area for each read, and the design names the
  distance to the swept region.
- The lap rest read only at the lap vertices: a long straight edge has no
  vertex where the rest can peak (the law has a case).
- A default sweep or overlap: no number in the design.
- One refusal for each bound: the decision names `FINISH_UNCLEARED` for
  both bounds; the reading and the bound in the refusal tell them apart.

**Not covered.**

- 2D Contour (a9) uses this stage alone, with no clearing. With no cuts
  the stage refuses (`FINISH_UNCLEARED`, no reading). a9 must give the
  region that its own passes or the air clear.
- The floor checks after clearing and after the finish (design 6, "no
  uncut floor") read the whole floor. They are checks of the controls in
  a8, not of this stage.
- The arc flattening of the geometry (`geo2d::ARC_TOL`, 0.005 mm) is ten
  times `LEAVE_LOW_TOL`. A clearing region with a concave round (the
  inside corners of a T pocket) has chords up to 0.005 nearer to the wall
  than the exact round. Number 1 above takes it into the lower bound.
- The rest reading of the stage holds the leads too. Inside the swept
  region a lead point reads the distance to the clearing cuts while that
  is below the bound (high, never low). The laws of controls 1 and 4 read
  the wall rest on their own (720 samples of each lap loop): 0.20000.

**Cost to change later.** Medium. One module (`finish.rs`, `finish/`) and
its law (`tests/laws/finish_lap.rs`, `finish_refusals.rs`); no caller yet.
A change of the bounds moves the readings of each kind at step 3 or later.

**Prepared next steps (facts only; no code in this PR).**

- Follow-up #7494: the side's 2D Pocket kind takes main's a2 seed pick for
  its helix start. It starts when #7540 (sync 4) merges into
  `side/path-kernel`. The seed pick is `entry::seed` in
  `crates/pathkernel/src/entry/seed.rs` (main, decision
  `4895-a2-seed-pick.md`). On `side/path-kernel` the kind's law is
  `crates/pathkernel/tests/laws/kind_pocket.rs`; there is no
  `crates/pathkernel/src/kind_pocket.rs`, so a scout must name the source
  file of the kind. Done means: each pin of sync 4 marked #7494 asserts
  the cut again, with no default flip.
- Sync 5: merge `main` into `side/path-kernel` again after #7540 merges, so
  that the switch PR #5332 is mergeable. Re-check #5332 with
  `gh pr view 5332 --json mergeable,mergeStateStatus` (on 2026-12-18 it
  read CONFLICTING, DIRTY). The 14 pins that sync 4 re-pinned are listed,
  with file, line and cause, in section 5 of
  `docs/decisions/4895-sync4-entry-checks-and-pins.md` (on the #7540
  branch); 13 of them name #7494 as their follow-up.
