## #7800 - V2 2D Adaptive plans straight walls

**Decided.** The spiral recipe fits the lap of each finish lap with the lap
fit (`fit::fit_lap`, #7776) in place of the round fit: an arc where the wall
proves round, a line part where it is exactly straight (or one exact chord
of the region polyline where no arc fits). The leads stay round fits. The
plan and the converter take line parts since the stage PR of #7800
(`7800-v2-finish-line-parts.md`); this PR changes the recipe only, and the
motion code passes the parts on.

- `SpiralPlan.arcs` holds `LapParts` (the lead in and lead out arcs and the
  lap parts). 2D Pocket's recipe keeps `LapArcs` and its round fit (its
  straight walls are #7791); `LapParts::from` hands its arcs to the shared
  finish steps, each arc one part, so its path does not change.
- On a round lap the lap fit gives the arcs of the round fit (#7776 law
  `arc_fit_the_lap_fit_takes_lines_on_a_square_and_the_same_arcs_on_a_round_wall`),
  so a round pocket's path does not change (the probe reads it).
- A lap of a faceted wall that is not round within 0.005 mm (an oval drawn
  as chords) was refused by the round fit; the lap fit gives its exact
  chords as line moves. Each line is on the region polyline of the wall
  (the lap at the tool radius), so it gouges no more than the wall's own
  facets. Dropped: keeping the refusal for such walls, which refuses each
  pocket of a mesh whose curved walls are not arcs.
- Kept refused: a sharp inside corner (the load limit, no corner relief),
  an outline that the spiral cannot cover from its entry point (the
  boundary field), islands (`7800-v2-adaptive-outlines.md`).

**Laws.** pathkernel `spiral_recipe_control_2_plans_the_t_lap_with_line_parts_on_its_straight_walls`
(the T lap of a8 control 2 runs end to end; each stage within its bound; the
top wall at Y46 is a line part; `arc_fit::check_parts` on each lap fit);
control 1 asserts that a round lap has no line part. Motion
`a_pocket_with_straight_walls_is_planned_with_line_moves_on_its_walls`. App
`planner_compare_adaptive_walls::v2_adaptive_of_a_pocket_with_straight_walls_finishes_them_with_lines_and_is_no_worse_than_the_old_planner`
(a stadium pocket: no gouge, no uncut floor, no rapid under the top, the
load bound, a G1 move along each straight wall of each level, the
experimental hold; the old planner's path of the same job reads no gouge
with the same law).

**Stamp.** No salt: each V2 Adaptive path that was planned before is the
same path (the round laps); a job that the fit refused had no V2 path to
keep.

**Cost to change later.** Low: one call in the recipe.
