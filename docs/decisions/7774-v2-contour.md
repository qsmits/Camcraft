## #7774 - 2D Contour on the V2 path planner

**Decided.**

- Under `DEBUGGING V2 PATHS` (or `CAMCRAFT_PLANNER=new`), 2D Contour plans
  with `contour_recipe` and the fit, one call for each level. The level ladder
  is the old one (`ContourParams::levels`), outside the kernel. The old
  planner stays the default, and its arm is not edited.
- The V2 path is a new arm of the match in `run_job_arms`. Each verification
  after the match runs on it as on the old path.
- **The wall is never assumed cleared.** `cleared` is built from the cached
  cutting moves of the operations ahead in the same setup: a flat end mill of
  the same diameter, not suppressed, each path raised to its surely removed
  column (`rest::credit`). At the level `z` only feed moves at or below `z`,
  upright, XY, inside the picked walls count. The swept region is the union
  of the tool discs on those cuts, shrunk by the tool radius. The leave is the
  least stock to leave of the operations that gave a cut. The finish stage
  then reads the moves against that leave, both ways. No cut, or a wall not
  shown cleared, refuses with `V2 contour needs the wall roughed first`.
- No convex corner places are given: the app has no record of them. A sharp
  inside corner with stock left is refused. A straight wall is refused by the
  fit (a7 question 3). So the V2 Contour runs on round walls today.
- The lead in is the Arc lead (radius, quarter turn). The lead out is the
  recipe's arc of the same radius and `LEAD_OUT_SWEEP` (17.35 deg), flat
  (lift 0), with no overlap. The old Arc lead out is a quarter turn.
- Each entry is a plunge at the start of the lead in, and only where the
  finish stage names it a plunge point in cleared material. Between laps the
  tool goes to the retract plane (pass link Retract) or to the clearance plane
  (Clearance). Between levels it goes to the clearance plane (level link
  Clearance or Auto).
- **Posting is held** (**Path kernel on main**): the path holds the note
  `experimental (DEBUGGING V2 PATHS):`. The post gate refuses it, and the
  operation row reads `needs_review`. A new generation with the switch off
  removes the note.
- **The hold is on the post only** (review of #7785). The post gate
  (`review_problems`) and the post's record stream (`op_streams_through`)
  refuse a V2 path. The walk that the stock simulation, the playback and the
  judges share (`gated_ops`) does not, so the user can look for a gouge of
  the V2 path. The post's re-judge of kept parts (`kept_rejudge`) judges the
  cache as it was made and makes no planner check: a cache exists only where
  its planner planned the kind, and the check refused an old-planner path
  while the switch was on. Dropped: the hold in `gated_ops`, which refused the simulation and
  the playback too; a `by_post` condition on the record stream, which a post
  by a named script does not set.
- No new crate dependency: the adapter is `camcraft-motion`
  (`machining2d::contour_v2`), which already depends on `camcraft-pathkernel`.

**Operation parameters, field by field.**

| Field | V2 |
|---|---|
| `stepdown`, `feed`, `plunge_feed`, `tolerance` | supported |
| `clearance_z`, `retract_z`, `top_z`, `bottom_z` | supported |
| `side` | Inside, or Auto that reads Inside; else refused |
| `climb` | true supported; false refused |
| `lead` | Arc supported; each other lead refused |
| `floor_stock`, `stock_to_leave` | 0 only; else refused |
| `tab_count` | 0 only; else refused |
| `tab_width`, `tab_height` | irrelevant without tabs |
| `entry` | Plunge only; else refused |
| `helix_radius` | irrelevant with a plunge |
| `blend_turns` | false only; else refused |
| `blend_radius` | irrelevant without blends |
| `tilt`, rotated WCS | a rotated WCS planned; a tilt refused (#7781, `7781-v2-contour-links.md`) |
| `chain_overrides` | refused when not empty |
| `finish`, `finish_feed` | refused when set |
| `picks` | refused when not empty |
| `links.level` | Clearance, Auto, Retract, Keep down, each link proved (#7781) |
| `links.pass` | Clearance, Retract, Keep down, each link proved (#7781) |
| `links.transition` | none or Plunge; Ramp, Helix, Arc refused (#7781) |
| `links.ramp_angle`, `helix_pitch`, `max_stay_down` | irrelevant with the above |
| `links.approach.compensation` | In computer; In control and Wear with the Perpendicular lead (#7779, `7779-v2-contour-comp.md`) |
| `links.approach.equal_steps` | supported (the level ladder) |
| `links.approach.*` set by the app (`center_cutting`, `tool_corner`, `tool_flute`, `stock_top`, `material_top`, `stay_down_closed`) | irrelevant |
| each other `links.approach.*` | default only; else refused |
| Boundary settings, open boundary, 'Do not touch' | refused |
| source | picked closed walls only: whole model, stock, open chains, DXF sketch refused |
| tool | flat end mill only |
| `stock_footprint` (app) | irrelevant: the plunge point is proved |
| coolant, spindle speed, `after`, `suppressed` | unchanged: not read by the planner |

**Dropped.**

- A dexel reading of the remaining stock as `cleared`: its cell is far coarser
  than the finish bound (leave + 0.005 mm).
- The lap of the walls as its own clearing: that assumes what must be shown.
- A second dispatch with its own verification: two gates can differ.
- Passes of a larger tool: their tool-centre lines are not this tool's.

**Not covered.** Passes of another setup, convex corner places, straight
walls, outside contours. Gap issues of #4895: #7775 (outside, conventional),
#7776 (straight walls, corners), #7777 (leads, approach, entries, picks),
#7778 (leave, floor stock, tabs, finish), #7779 (compensation), #7780 (open
chains, sources, Boundary), #7781 (tilt, WCS, links), #7782 (more earlier
passes).

**Cost to change later.** Low: one adapter module, one app module, one rest
reader, one arm.

### The file layout (review of `2489d1dd2`, **400-line files**)

- **Decided.** No file over 400 lines grows. The V2 Contour arm of
  `generate.rs` is one call to `generate/v2/contour.rs`, which builds the
  `ContourParams` and holds the refusals. The cleared passes ride on the
  job's planner (`planner_choice::JobPlanner`), so `GenJob` keeps its
  fields; `wall_passes` lives in `rest/ahead.rs` next to `ahead_of`; the
  post hold is one call in `posting.rs` (`posting_review::unheld`); the
  `V2_EXPERIMENTAL` note is in `planner_choice.rs`. The offset for the call
  in `generate.rs` is `stock_to_leave_of`, moved whole to `generate/leave.rs`.
- **Dropped.** Leaving the move of the V2 arms to #7798: the rule holds for
  each head.
