## #4895 - Step a3: the boundary field stage (1a)

**Decided.**

- Step a3 is row a3 of section 7.2 of `docs/design/path-kernel-k0-rev3.md`:
  "boundary (1a): new stage (4.1)", law `boundary_field`. The shared stage
  is the new boundary stage; `Stage` gets the value `Boundary`. No other
  stage changes, and no stage calls the new one yet: the guide (a4) and the
  recipes (a8, a9) take the field. The kernel stays behind
  `CAMCRAFT_PLANNER`; no default changes.
- The stage is `boundary::boundary_field(region, seed, input)`. Its inputs
  are the kernel region, the `Seed` of a2 (S and r0), and `FieldInput`: the
  cap (optional), the corner round, the ray count, the step and the
  tolerance. It returns `Verdict<BoundaryField>` (done) or a named refusal.
- S is the centre of the helix (design 3.2 and 6.4; the a2 seed). The a1
  decision calls the end of the helix S; the field does not use that point.
- The rays: `n` rays from S at the angles `k * 360 / n` degrees, from +X,
  counter-clockwise. The controls use 3600 (4.1). The stage takes 3 to
  36 000 rays (ten times the controls) and at most `MAX_SEED_EDGES`
  (20 000, the bound of a2) edges; else `BAD_FIELD_INPUT` or
  `FIELD_TOO_LARGE`.
- The field covers the piece of the clearing region that holds S (2.4: each
  piece gets its own seed).
- The step is an input (answer of the dispatcher, Q3): 4.1 does not list it,
  but 2.4 defines `FIELD_JUMP` as "a jump above the step between two
  neighbour rays". The stage gives the first such jump; the controls use
  1.6.
- The corner round (answers Q1 and Q2):
  - The pieces that the round cuts off are found by the opening of the
    piece (shrink by the round, grow back by the round).
  - A cut-off piece that lies deeper than the tolerance is a sliver. It is a
    corner sliver only when its wall points form one run of two straight
    pieces (within the tolerance) that meet at the point deepest from the
    opening, and the chord of the run lies in the opening (a convex
    vertex). That point is the sharp convex vertex.
  - Each corner sliver gives one convex corner place: the sliver grown by
    one tool radius (5.3, `4895-convex-corner-place.md`). Its round is the
    exact circle of the corner round tangent to the two walls of the vertex.
  - A cut-off piece that is not a corner sliver (a passage or a spur
    narrower than twice the round) is no place. The rays stop at the cut of
    the opening there, the piece stays uncovered, and the strategy result
    names it (`SPIRAL_NOT_STAR`). Uncovered area is never hidden.
  - No corner round: no place.
- R(phi): the first hit of the ray on the edges of the piece; where the hit
  is on the walls of a corner place between its vertex and a tangent point,
  the hit on the exact corner round; where the hit is inside a cut-off
  piece that is no place, the hit on the opening; then capped. The hit kind
  is `Wall` (an outer loop), `Island` (a hole) or `Cap`.
- "The exact ray distance" of the law is the ray distance to the clearing
  region that the stage gets (its edges), with each corner round as a true
  circle. The law computes it on its own: the circles of controls 1 and 4,
  and for control 2 its own ray cast on the clearing region with the six R2
  rounds at the corners of 6.2.
- The uncovered area: the piece less the star polygon of the rays grown by
  the tolerance, less the places. Each piece of it is one `Gap`.
  `strategy_result()` gives `FIELD_JUMP` for a jump, else `SPIRAL_NOT_STAR`
  for an uncovered area above 0.1 mm2 (2.4), else none. Both are results
  for the strategy choice, not refusals.
- Refusals by name, all of stage `Boundary`: `SEED_OUTSIDE` (S not in the
  clearing region, or in a part that the corner round cuts off),
  `FIELD_TOO_SMALL` (R <= r0 on a ray, with the place), `BAD_FIELD_INPUT`,
  `FIELD_NOT_PLANAR`, `FIELD_GEOMETRY`, `FIELD_TOO_LARGE`.

**Why.**

- Section 4.1 lists its outputs, invariants and law, but the regions of the
  kernel are polygons: the flattened circles of controls 1 and 4 have many
  vertices below 180 deg. Read literally, "a sharp convex vertex is a vertex
  below 180 deg" gives hundreds of places there, against 6.1 and 6.4
  ("none"). The sliver rule needs no angle threshold and gives none there:
  the round moves a flattened circle by far less than the tolerance.
- This goes beyond the wording of 5.3 on one point: 5.3 gives a vertex with
  no corner round the load place as its convex corner place. Here, with no
  round there is no place. The `SPIRAL_NOT_STAR` area is then counted
  everywhere, which is the stricter reading. The later guards (the leave
  bound, the floor checks) read the places from their own stages.
- The opening alone would also round off passages and spurs. A place
  exempts guards, so only a corner sliver may give one.
- The geometry flattens the arcs of an offset within `ARC_TOL` (0.005 mm).
  The opening re-flattens the rounds, which put R up to 0.0034 off near a
  tangent point, above the 0.001 of the law. Thus R uses the exact circle of
  each round, and the opening serves only to find the cut-off pieces.

**Dropped.**

- A fillet at each vertex below an angle threshold: no threshold is given,
  and any number would be a guess.
- R on the opening polygon: off by up to the flattening, above the law.
- The analytic control shape as the reference of the law: the region stage
  already flattens the inner-corner arcs R4.2 of control 2 within
  `ARC_TOL`. Against the analytic T, R is off by up to 0.0167 (at phi 194.4
  deg, a ray at about 14 deg to the flattened arc; 402 of 3600 rays above
  0.001). That reading belongs to the region stage, not to this one.
- A place for each sliver: it would hide a passage or a spur that the
  spiral does not reach.

**Open.**

- Whether the 0.001 of the law is meant against the analytic control shape.
  Then the region stage would need a finer flattening of its round joins
  (a shared geometry constant), which is out of the scope of a3.

**Cost to change later.** Low. One module (`crates/pathkernel/src/boundary/`)
and its law; no caller yet.
