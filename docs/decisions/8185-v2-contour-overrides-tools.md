## #8185 - V2 2D Contour: the per-chain overrides and the tool kinds

**Decided.** Under DEBUGGING V2 PATHS, 2D Contour plans a bull nose, and it
plans a contour with per-chain override rows on picked walls as the old
planner does. The tool shape goes to the kernel from the caller: the corner
radius of the tool is a field of the V2 job (`ContourJob::corner`), and the
contour builds the kernel disc with it (`ToolShape::disc(r, corner, ..)`).
A ball, a chamfer mill and each other kind stay refused, as the old 2D
Contour refuses them. The per-chain overrides of a DXF sketch keep a
refusal by name until V2 plans a sketch source (#7780).

| Part | Decision | Reason |
|---|---|---|
| Which tool kinds | A flat end mill and a bull nose (`tool_law::FLAT_MILLS`, the row of 2D Contour) | The issue's "each milling tool kind that the old 2D Contour accepts" (#4895, decision 14). The tool law refuses each other kind at the door of the generate command, the same on both planners (`tool_gate::tool_problem`), and at each tool assignment (`EditOperationLinks`). |
| The ball of acceptance check 2 | Refused on both planners, by the tool law; V2 refuses it by name past the door too | Check 2 names a ball, but the old 2D Contour refuses a ball ("a 2D Contour operation cuts with a flat end mill or bull-nose"), so check 3 governs it: a kind that the old planner refuses is refused on V2. |
| The lap of a bull nose | The lap of the flat end mill of its diameter, byte for byte | The walls are vertical. Each horizontal section of a bull nose at or above its tip is a disc of at most the tool radius, so the radius is the exact distance from the wall for each height of the cut, and the disc of that radius bounds the tool against the wall. The old planner reads only the diameter for the lap as well. |
| Where the corner radius acts | In the kernel tool shape: the entry stage reads the flat bottom (`radius - corner`), so a helix wider than it is refused (`HELIX_CORE`), never planned with a core left | A helix that a flat end mill cuts leaves a core under a bull nose. The finish laws read the tool radius only, which is exact for vertical walls (above). |
| The cleared material | Unchanged: only the passes of a flat end mill of the same diameter prove the wall cleared (`rest::ahead::wall_passes`) | A bull nose at a place of the flat end mill sits inside the column that the flat end mill cut, so those passes prove the room for it. A bull-nose pass cuts less at its tip; reading it as cleared is not proved, so it is still not read (a named refusal, never a gouge). |
| The foot of the wall | A note on the V2 path: "the bull nose leaves a round of R mm at the foot of the wall: the wall is cut to its face down to Z..." | The corner leaves that round on the last level. The note says it; the old planner leaves the same round without one. Where the cut is no deeper than the corner radius, the note says instead that "the round covers the full depth of the cut", and never names a Z at or above the top of the cut. |
| Overrides on picked walls | Planned as without them | The old planner reads the rows only on the chains of a DXF sketch (`contour_sketch.rs`). On picked walls an Inside, Outside or reverse-only row changes no move, and a Left or Right row is refused by the door of each job (`contour_chain_rows::generation_check`) on both planners with the same text. The V2 refusal of before held a plan that the old planner makes. |
| Overrides on a DXF sketch | Refused by name: "does not plan the per-chain overrides of a DXF sketch yet", before the sketch refusal | V2 does not plan a sketch source on `main` (#7780). The refusal stays when a sketch source lands, so an override row is never dropped in silence, whichever PR merges first. |
| The old planner | No change | The only lines that move outside the V2 path are the two V2 arms of `generate.rs` (a new field of the V2 job). |

**Dropped.** Planning a ball on V2: the old planner refuses it, and a ball
on a vertical wall cuts the wall only at its equator, so the V2 lap would
need a new law for the floor. Reading a bull-nose pass as cleared: it would
need the cleared column of a torus, which no stage proves. Moving the tool
door into the motion layer: the app layer holds the tool kind, and the door
of the tool law is the one place that names the kinds.

**Laws.**
- `machining2d::contour_v2::tests::tool_tests`: a bull nose gets the lap
  of the flat end mill of its diameter; a helix of R 2.5 plans for a flat
  end mill and a corner of 0.5 and is refused by `HELIX_CORE` for a corner
  of 1; a corner radius below 0, above the radius or not finite is refused
  by `BAD_TOOL`.
- `machining2d::contour_v2::tests::tool_probe`: random walls (rectangles,
  polygons, Ls, stars, round walls), inside and outside, random tool radius,
  corner radius (flat, bull nose, the kernel's ball-shaped disc), entry,
  lead, leave and depth. An oracle of its own judges each planned path: no
  move in the material nearer to a wall than the tool radius (exact
  segment distances, arcs in chords of 0.1 micron sagitta), on the cut side,
  none below the floor, no rapid across in the material; each wall point
  whose tangent disc of the tool radius stays off the walls is within the
  radius of the lap at each level. Each refusal carries the V2 name and the
  way back to the old planner; `HELIX_CORE` holds exactly when the helix is
  wider than the flat bottom (a Helix entry, or the helix that a Ramp or a
  Plunge falls back to), and each other refusal of a bull nose or a
  ball is the refusal of the flat end mill on the same job.
- `view_prefs::planner_compare::tools`: a bull nose plans on both planners;
  the V2 path has no gouge and no rest, the stock simulation with the real
  bull nose finds no gouge cell, the post stays held; a helix wider than its
  flat bottom is refused by `HELIX_CORE`. A contour with an override row
  for each chain plans on both planners as without; a Left row is refused
  by the same door on both. A ball and a chamfer mill are refused by the
  tool law, and by name on V2 past it.
- `contour_dxf_sketch::closed_chain_overrides::v2_refuses_the_overrides_of_a_dxf_sketch_by_name`:
  a V2 2D Contour of a DXF sketch chain with one override row gets the
  refusal of the sketch overrides, and the same job without the row gets
  the sketch-source refusal; it reaches the plumbing of the row
  (`chain_overrides: !chain_overrides.is_empty()`) through `generate`.

**Overlap with #8114.** The bull-nose note says "the wall is cut to its
face down to Z(bottom + rc)". That holds while V2 refuses stock to leave
and floor stock. #8114 plans both: then the wall is cut to the stock to
leave, and the last level sits at the floor stock. Whichever of #8114 and
this PR merges second words the note by the stock to leave and the floor
stock.

**Cost to change later.** Low: one field of the V2 job, one door in
`generate/v2/contour.rs`. A ball, or the overrides of a sketch source, are
each one arm there and one law in the kernel.
