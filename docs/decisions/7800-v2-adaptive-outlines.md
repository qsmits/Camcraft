## #7800 - V2 2D Adaptive: several outlines, and what stays refused

**Decided.** The gap issue names four inputs that V2 2D Adaptive (Spiral)
refused (#7798). Each is now planned with a law against the old planner, or
stays refused by name with its reason below. The work is split into PRs:
this first PR plans several outlines; straight walls follow in their own PR
(they change a shared stage, see below).

- **Several outlines: planned.** Each outer loop of the picked area is its own
  job of the spiral recipe: all levels of the first outline, then all levels
  of the next, in the order of the loops. Each level is the same kernel plan
  as for one outline. All the levels of all outlines go to one `emit_levels`
  call, so the tool goes from one outline to the next as it goes from one
  level to the next: up to the clearance plane, across, down by the helix of
  the next outline. No new move rule and no new stage: the converter already
  holds a lateral rapid at or above the clearance plane only.
  - One radial step for the whole job (`hold_load` judges the moves of all
    outlines on one stock over all walls), so an outline that overloads
    makes each outline plan again at the smaller step. Dropped: a step for
    each outline, which needs one emit for each outline and a join of the
    toolpaths that no stage proves.
  - A refusal of one level of one outline refuses the job, and its text
    names the level and the outline (`at Z-2.000, in outline 2 of 3, ...`):
    the recipe's refusals, an incomplete plan, the finish plunge and the
    other refusals of the level's steps. A converter refusal counts its
    level within its outline (`outline 2 of 3, level 1, step 4`), not across
    all outlines. The text of a job of one outline does not change. Dropped:
    leaving an outline uncut with a note (what the old planner does for a
    piece with no entry room), which is a silent part cut on the safety
    floor.
  - "Outline k" follows the loop order of the normalized region (the order
    of its outer loops after the union), not the order in which the user
    picked the outlines. Most refusal texts also carry an XY; the recipe's
    "the tool does not fit" does not. Dropped for now: adding the outline's
    centre to every text, which needs its own pin and room that
    `adaptive_v2.rs` (at the 400-line limit) does not have.
  - Order: each outline whole, then the next. Dropped: each level across
    all outlines, which crosses between the outlines once for each level.
  - Pins: motion `two_outlines_are_planned_one_after_the_other` (each
    outline whole, its feeds as many as those of the two outlines alone,
    each crossing a rapid at the clearance plane, a refusal in a job of two
    levels names its Z and its outline, a refused finish plunge names them
    too, and the converter's level count within an outline); app
    `planner_compare_adaptive_outlines::v2_adaptive_of_two_outlines_cuts_each_whole_without_gouge_and_no_worse_than_the_old_planner`
    (two round pockets in one block: no gouge of either wall, no uncut floor
    point of either, the load at most the optimal load plus 10 %, the
    experimental hold, and the old planner's path of the same job reads no
    gouge with the same law).
- **Islands: still refused** ("does not plan islands yet"). The spiral of
  the recipe follows the boundary field seen from its entry point; an island
  in the clearing region hides the stock behind it, and the boundary field
  refuses such an area (`SPIRAL_NOT_STAR`). The next strategy that plans it
  (the edge-walking fronts, milestone b of the a8 record) is a new algorithm
  of a shared stage. Planning each island side as its own outline is not
  possible either: the area around an island is one connected region.
- **Outlines that are not star-shaped: still refused**, by the boundary field
  (`SPIRAL_NOT_STAR`, `FIELD_JUMP`, with the fix that names the next
  strategy). Same reason as islands. Dropped: cutting such an outline into
  star-shaped pieces, whose shared edges no stage clears or proves.
- **Straight walls: next PR.** The finish fit of the spiral recipe takes
  round runs only (`fit_round`). The lap fit that splits a lap into arcs and
  line moves exists (`fit_lap`, #7776), but the finish step of the kernel
  plan (`FinishRun`) and the converter's finish lap carry arcs only. That
  change is a shared-stage change (the plan and the converter), so it goes
  in its own PR with the laws and comparisons of each operation at step 3.

**Stamp.** No salt. A job of one outline gives the same path as before (the
probe below reads each one-outline path equal to main's). A job of several
outlines was refused under V2 and had no V2 path to keep, so no saved path
goes stale; the stamp of the V2 choice (`planner-v2-8181`) already holds the
job as planned by V2.

**Probe** (head against a main build, one release test that plans random
round outlines, one or several, D 4 to 10 mm, at random loads, helix radii
and stepdowns): each one-outline case equal to main's path or main's
refusal; no case that main plans is refused or changed; each path of
several outlines with no gouge sample, no uncut floor point and no rapid in
the stock (the numbers are in the PR).

**Cost to change later.** Low: one function of the motion module and the
loop over the outlines.
