## #7777 - V2 2D Contour: the other leads, approach settings, entries, picks and blends

**Decided.** Each option stays refused by name under DEBUGGING V2 PATHS,
with the reason below. The old planner plans each one (turn DEBUGGING V2
PATHS off). Each refusal now names the exact option, and a comparison law
reads each one.

| Option | V2 | Reason |
|---|---|---|
| Lead None, Linear, Tangential, Perpendicular | refused: "plans the Arc lead only: <the lead> is not planned yet" | The finish stage proves two lead shapes against the region: the Arc and the S (`pathkernel::finish::LeadKind`). No kernel law reads a straight, perpendicular or half-circle lead, so V2 cannot prove that one stays in cleared material. No lead at all would start the cut on the wall. Under In control and Wear the Perpendicular lead is planned (#7779). |
| Entry Ramp, Helix, Arc | refused: "does not plan a ramp / a helix / an arc entry yet: it enters by a plunge in cleared material" | The V2 contour enters by a plunge where the finish stage names a point in cleared material (`FinishLap::plunge`). The kernel entry stage (ramp, helix) is not on the contour recipe, so a ramp or a helix would be a move that no stage proves. Ignoring the setting would drop a user choice. |
| Start pick, exit pick | refused: "does not plan a picked start point / a picked exit point yet" | The finish lap starts where the stage proves the lead; no stage moves the start of a lap to a picked point. |
| Turning-point blends | refused: "does not plan turning-point blends yet" | The finish stage plans the lap of a round wall; a blend fillet at a turn has no stage. |
| Each Lead in / Lead out approach setting | refused: "does not plan the Lead in / Lead out approach setting <name> yet" | The lead-out is the stage's arc (`LEAD_OUT_SWEEP`), flat, with no overlap; the stage reads no extension, lead height, lead feed, ramp, helix, arc ramp, predrilled entry, approach distance, feed start, stock-top rapid, entry feed, engagement limit or axis start. The first setting that is not its default is named (`contour_v2_approach.rs`); each field of `Approach` is named, so a new one does not compile until its author decides. |

**Dropped.** Planning the Linear or Perpendicular lead as an unproved move:
the Prime Directive asks for a proof or a refusal. Ignoring an entry or an
approach setting on V2: a path that silently drops a choice is a wrong path.

**Laws.** `machining2d::contour_v2::tests::each_option_that_v2_does_not_honour_is_refused_by_name`
has one case for each lead, entry, pick and the main approach settings.
`view_prefs::planner_compare::each_lead_entry_pick_and_blend_option_plans_on_v1_and_is_refused_by_name_on_v2`
reads the two planners on the roughed pocket: the old planner plans each
option, V2 refuses it by name.

**Not covered.** Planning these on V2 needs kernel stages: a proved straight
lead, the entry stage on the contour recipe, a pick on the finish lap, a blend
stage. Each is a kernel change of #4895.

**Cost to change later.** Low: each refusal is one arm; a stage PR replaces
its arm with the plan and its law.
