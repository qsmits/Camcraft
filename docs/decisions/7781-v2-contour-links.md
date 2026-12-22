## #7781 - V2 2D Contour: a rotated WCS, a 3+2 tilt, level transitions and links

**Decided.** Under DEBUGGING V2 PATHS, 2D Contour plans a rotated WCS, the
retract-plane and keep-down links between levels and between laps, and the
Plunge level transition, each link proved. A 3+2 tilt and the Ramp, Helix
and Arc level transitions stay refused by name, with the reasons below.
The maintainer session ordered the issue (coor seq 129379).

| Option | V2 | Proof or reason |
|---|---|---|
| Rotated WCS | planned | `generate` carries the walls into the frame of the WCS (`wcs_yaw::enter`) and the path back (`exit_path`); V2 now carries the earlier passes into the same frame (`WcsYaw::enter_moves`), so it reads the cleared material where the walls are. |
| 3+2 tilt | refused: "does not plan a 3+2 tilt yet: a tilted job plans a whole model, and V2 plans picked walls only" | A tilted job refuses a picked selection before any planner (`job.rs`), and V2 plans picked walls only (#7780 is the whole-model source). No tilted job reaches the V2 planner; a plan for it waits for #7780. |
| Retract-plane link (levels, laps) | planned | Up to the retract plane, across, down to it, a plunge at the next plunge point. `ContourParams::validate` holds the retract plane at or above the top. |
| Keep-down link (levels, laps) | planned | One line at the depth of the lap that ended, then a plunge at the next plunge point (in cleared material at its level). The line is proved when it is within the maximum stay-down length and each point of it is the centre of a tool disc inside the material that the earlier passes and the laps of that level cleared (the paths swept by the tool radius and eroded by it). Else it lifts to the retract plane with a note that names the reason (`links::TOO_LONG`, `links::NOT_PROVED`). |
| Plunge level transition | planned | It is the V2 entry of each level. |
| Ramp, Helix, Arc level transition | refused: "does not plan a ramp / a helix / an arc level transition yet: it enters each level by a plunge in cleared material" | No entry stage is on the contour recipe (#7777: the same for the entry). |

- The old planner ramps a keep-down level link along the ring; V2 plunges
  at a point that the finish stage proved in cleared material. Both stay in
  cleared material; the V2 descent is shorter.
- Auto between levels stays the clearance link on V2 (as in #7774).

**Dropped.** The path kernel link stage (`pathkernel::link`) for the
keep-down proof: it proves links of the clearing order against a kernel
region of planned cuts, and the contour recipe has no order stage; the
proof above reads the same cleared material with less plumbing. Planning a
tilt now: it needs the whole-model source of #7780.

**Laws.**
- `machining2d::contour_v2::tests::each_level_link_is_proved_or_lifts_by_name`:
  Retract crosses at the retract plane; Keep down stays at depth, plunges,
  stays in cleared material; a stay-down limit too short lifts by name; the
  Plunge transition plans.
- `machining2d::contour_v2::tests::a_keep_down_link_across_uncut_material_lifts_by_name`:
  two pockets that no cut joins; the keep-down link between their laps lifts
  with `NOT_PROVED`; no cut crosses the wall between them.
- The refusal table: the Ramp, Helix and Arc transitions by name.
- `view_prefs::planner_compare::frames`: under a WCS turned 30 deg about a
  point off the pocket, both planners plan and the V2 path comes to the wall
  all round in the setup frame; with two levels, both planners plan the
  Retract and the Keep down level link, V2 crosses at the retract plane or
  stays down.

**Cost to change later.** Low: the links are one module
(`contour_v2_links.rs`); a tilt is one refusal line.
