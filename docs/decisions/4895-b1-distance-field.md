## #4895 - Step b1: the island-aware distance field stage (1b)

**Decided.**

- Step b1 is row b1 of section 7.3 of `docs/design/path-kernel-k0-rev3.md`:
  "distance (1b): new stage (4.2)", law `distance_field`. The shared stage
  is the new distance stage; `Stage` gets the value `Distance`. No other
  stage changes, and no stage or recipe calls the new one yet: the order
  (b2), the hairpin (b3) and the recipe of the fronts (b5) take the field.
  No a1 to a8 API changes. The kernel stays behind `CAMCRAFT_PLANNER`
  (`PlannerEngine::New`); no default changes; posting stays held.
- The stage is `distance::distance_field(region, seed, input)`. Its inputs
  are the kernel region, the `Seed` of a2 (S), and `DistInput`: the step,
  the first front rho0 and the tolerance (4.2). It returns
  `Verdict<DistanceField>` (done) or a named refusal.
- **The walls are lines.** The kernel region is a set of loops of points
  (the region stage flattens each arc within `ARC_TOL`); no type that
  carries arcs reaches the stage. So a shortest path bends only at the
  reflex vertices of the walls, and the field is exact on the region that
  the stage gets (the reading of "exact" of `4895-a3-boundary-field.md`).
  The method: the reflex vertices are the roots; their path lengths come
  from Dijkstra over the visibility graph, with an edge only where the
  segment is tangent to the wall at both ends (a shortest path bends only
  there); g(p) is the least `d(root) + |p - root|` over the roots that see
  p along a tangent.
- **The fronts.** Front k is `g = rho0 + k * step`, for k = 0, 1, ... up to
  the largest g (the first empty front ends the list). Each front is a
  list of exact arcs: about S, or about a reflex vertex. On a flattened
  island arc the arcs about its vertices are the polygon form of the
  involute of design 4.2; two neighbour arcs meet on the line through
  both centres, so they join with a tangent. Each arc is cut at the walls,
  at the shadow rays of the path tree, and at the circles of the roots that
  are neither its ancestors nor its descendants (the cut locus); a cut
  piece is kept where its root gives the least path (tested at its
  middle).
- **The branches.** The pieces of a front are chained where two ends meet
  within `KERNEL_TOL` with the same direction. A chain end is `CutLocus`
  when it meets the end of another chain at an angle, else `Wall` when it
  is within the tolerance of a wall; any other end is refused
  (`DIST_GEOMETRY`). A front with no end is closed. The cut locus of the
  output is the set of the `CutLocus` ends of the fronts (`cut_points`);
  the whole cut locus as curves is not built (b2 needs "the cut locus
  ends").
- **The first front is an input** (4.2: "the first front"). The law gives
  21.6 for control 4 (design 6.4: rho = 21.6 .., the cap 20 plus one
  step). Whether the recipe passes the opening radius or the radius plus
  one step is b5's choice (`4895-control3-setup.md`: "from the radius of
  the opening").
- **Pieces.** The stage takes one piece of the clearing region: a second
  piece (another outer loop) has no path from S and is refused
  (`FRONTS_NOT_REACHED`, with a point of that piece), as
  `4895-a2-seed-pick.md` says ("a piece that S does not reach is a refusal
  ... never a silent gap").
- Refusals by name, all of stage `Distance`: `FRONTS_NOT_REACHED`,
  `DIST_TOO_MANY`, `BAD_DIST_INPUT` (a step, first front or tolerance that
  is not a positive finite number below 1e12 mm, or a tolerance not below
  the step), `DIST_NOT_PLANAR`, `DIST_GEOMETRY`, and `SEED_OUTSIDE` (S not
  in the region, the name of a2). Each is forced by its own law; the
  geometry refusal by a unit law in `distance/branches.rs`.
- **Exact and sampled.** g and the front pieces are exact on the region of
  the stage (each check of the stage itself, the midpoint test of a cut
  piece included, is an exact test at a point). The law samples: g at 10 000 points against the closed form
  (0.001); a second-order fast-marching grid at the deep nodes of a 1 mm
  lattice (0.15; the grids of number 3 below); each piece at five points (g = rho within 0.001,
  inside the region); one step along the gradient from the inner points of
  each piece to the next front (within 0.001).

**Why.**

- Design 4.2 asks for exact fronts; `4895-distance-field-exact.md` drops a
  grid as the source. On a polygon region the polygon shortest path map is
  that exact construction (Lee and Preparata 1984; Mitchell 1996).
- The tangent filters are necessary conditions of a bend, so they never
  drop the true path; they only cut the work.

**Dropped.**

- Arcs in the walls and involute pieces of true circles: no arc type
  reaches the stage (the region is points only). It needs a region with
  arcs (a change of the region stage, outside the one stage of b1).
- `DIST_WALL_KIND` ("a wall piece is not a line or an arc"): every wall
  piece of the kernel region is a line, and `Loop::new` refuses a
  non-finite point and drops a repeated one, so no input reaches it. It is
  not defined, so no refusal is dead; it comes with a region that carries
  arcs.
- A visibility graph with an edge for every visible pair: the same field
  at much more work.
- The piece of S only, with the other pieces silent (as the boundary field
  does): a silent gap.
- A front-piece count bound beside the work bound: the work bound limits
  the pieces too (each piece starts at a cut that the work counts).

**Readings (release, head of this PR).**

- Control 4 (S at X29.1395 Y-11.8237, rho0 21.6, step 1.6): the clearing
  region has 720 outer and 1440 pin vertices; each pin vertex is a root.
  41 fronts, rho 21.6 .. 85.6; 16 497 pieces; each front has two
  branches (one on each side of the pin); the fronts from 21.6 end on the
  two walls, the last ones on the outer wall and at the cut locus (11 cut
  points, all on the line from S through the pin centre, within 0.001).
  g against the closed form: within 0.001 at 10 000 points. The grid: about
  0.02 where S sees the node (grid 0.1); in the shadow of the pin 0.27 on
  the grid of 0.1 and 0.13 on the grid of 0.05 (the grid's own wall error,
  first order in h). The field takes 3.3 s in release (about 20 s in a
  debug test).

**Waits for the maintainer.** The PR stays a draft until his answer.

1. `MAX_DIST_WORK = 2e9` (`distance::MAX_DIST_WORK`): the work bound of
   `DIST_TOO_MANY`, the upper bound of the front count (from the largest
   root length plus the diagonal of the walls) times the roots times the
   roots and the edges, and the same count in the path search. No file
   gives the number. Pinned by
   `distance_field_refuses_more_work_than_its_bound_before_any_front`
   (control 4 at the step 1.6 is under it, at 0.002 over it; the law reads
   the constant). Dropped: the 2e8 of `MAX_SEED_WORK` (a2): control 4 at
   the step 1.6 reads about 5.8e8 units (111 fronts by the bound x 1441
   roots x 3601 roots and edges), so it would be refused. With 2e9,
   control 4 runs down to the step 0.5 (1.8e9) and is refused at 0.4
   (2.3e9); the field of control 4 at 1.6 takes 3.3 s in release.
2. The largest g of control 4 is 86.738 (on the outer wall, on the line
   from S through the pin centre: the cut locus), so the fronts of 4.2
   ("up to the largest g") run 21.6 .. 85.6, 41 fronts. Design 6.4
   says "rho = 21.6 .. 84.0" and "40 in branch A and 40 in branch B". The
   law follows 4.2 and pins the count from the closed form. The question
   (for b2 and b5): is 84.0 the last front, with the rest (g in 84.0 ..
   86.738, near the cut locus) left to the tool radius, or does 6.4 need
   the new number?
3. The grid of the law `distance_field`: design 4.2 gives "a fast-marching
   grid of 0.1 mm as an independent check within 0.15". The grid of 0.1
   (second order, axis and diagonal stencils) meets 0.15 where S sees the
   node (0.02), but not in the shadow of the pin (0.27): its staircase wall
   costs it a first-order error (0.13 at 0.05). The law checks the grid of
   0.1 on the nodes that S sees, and the grid of 0.05 on every node, both
   within 0.15. Pinned by
   `distance_field_control_4_agrees_with_a_fast_marching_grid`. Dropped: a
   limit of 0.3 for the grid of 0.1 in the shadow (a looser number).
4. `JOIN_TOL = KERNEL_TOL` (1e-6, an existing number) and the direction
   tolerance 1e-6 rad of a tangent join (`branches::ANGLE_TOL`, new): the
   cuts are exact, so the ends meet within the rounding. Pinned by the
   law `distance_field_control_4_splits_each_front_at_the_pin_into_two_tangent_branches`.

**Not covered.**

- A segment that passes exactly through a wall vertex into a wall counts
  as seen (the orientation test reads a touch as no cross); a crossing
  needs a proper cross. Not exercised.
- The controls 2 and 3 (the T pocket): the T has reflex vertices on its
  flattened inner rounds; no law of b1 runs it (control 3 is b5).

**Cost to change later.** Low. One module (`crates/pathkernel/src/distance/`)
and its laws; no caller.
