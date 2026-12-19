## #4895 - Step a4: the morphing spiral guide (stage 2)

**Decided.**

- Step a4 is row a4 of section 7.2 of `docs/design/path-kernel-k0-rev3.md`:
  "guide (2): the morphing spiral (3.1)", law `spiral_guide`. The stage is
  `guide::spiral::spiral_guide(region, field, input)`. It takes the
  boundary field of a3 (S, r0, the rays) and `SpiralInput` (the step, the
  start angle, the tolerance), and returns `Verdict<MorphSpiral>` or a
  named refusal of stage `Guide`. No other stage changes, and no stage or
  recipe calls the guide yet (a8 does). The kernel stays behind
  `CAMCRAFT_PLANNER`; no default changes.
- The blend of 3.1: `r = r0 + (R(phi) - r0) t`, with
  `N = ceil(max over the rays of (R - r0) / step)` turns. N is raised by one
  only where the float quotient leaves `(R - r0) / N` above the step.
- The samples are the rays of the field: the point `j` is on the ray
  `start + j` (mod n) at `t = j / (n N)`. R is exact at each point, and no
  rule interpolates R between the rays. This choice was approved by the
  dispatcher. The curve between two rays is the straight move; the fit
  stage (a7) makes the arcs.
- The start angle is an input. Its default is 0 in the formula of 3.1, the
  control-2 law passes 90 deg (the a1 measurement), and the a8 recipe sets
  the real value. An angle that is not on a ray within the kernel
  tolerance (at the largest R) is refused (`SPIRAL_START_OFF_RAY`): the end
  of the spiral at the start angle needs R there.
- The closing loop is one full closed lap on R(phi), n moves from the
  spiral end back to it. The maintainer answered the closing question
  (2026-12-17, measured on his control programs): a full closed lap on a
  circular wall (control 1: two 180 deg arcs, r constant within 0.001), and
  the contour on any other wall (control 2: no circular lap). One lap on
  R(phi) is both: R is constant on a round wall, and R(phi) is the contour
  seen from S on any other wall. The "adds the last half turn" text of
  `4895-controls-pin-the-step.md` (Q2) is the stale reading, and this
  measurement supersedes it. The merged file is not changed in this PR.
- Where the lap meets a concave wall between two rays, the straight move
  leaves the clearing region. On control 2 the lap move across a concave
  R4.2 join of the T, seen at a grazing angle, leaves it by about 0.03 mm,
  above the tolerance; the first run of the law refused it at X-14.61
  Y24.18. Such a move of the lap takes the vertices of the clearing contour
  in its wedge that S sees (the first hit of their ray is the vertex), in
  angular order. This is the contour of the maintainer's measurement, and
  it is R(phi) itself at those angles, so no R is interpolated. The whole
  curve is checked again afterwards. A convex wall (control 1) takes no
  contour point; the lap is the n moves on R.
- The step: the law pins the formula and the limit, not the reference
  numbers. The maintainer's reference grows at the cap rate (0.4 a quarter
  turn = 1.6 a turn, the step). The formula grows `(R - r0) / (4N)` a
  quarter turn (control 1: 17.8 / 48 = 0.371), which is under that rate.
  Both obey the limit: never above the step a turn, so never above step / 4
  a quarter turn. The first-quarter growth of 0.2 comes from the
  maintainer's measurement message, not from a decision file, and it is not
  pinned. The reference's 11.5 turns of control 1 (12 by the formula) is
  not pinned either: the count is reported (decision 9).
- Between two rays, the step per turn is at most the larger of the two ray
  steps. Proof: the move from the ray hit `a` to the ray hit `b` meets the
  ray at `alpha` in the wedge at `1/r = w1/a + w2/b`, with
  `w1 = sin(delta - alpha) / sin delta`, `w2 = sin alpha / sin delta` and
  `W = w1 + w2 >= 1`. Along one turn, `a - r0` and `b - r0` grow in
  proportion (both by `dt`), so
  `dr = r^2 (w1 (a - r0) / a^2 + w2 (b - r0) / b^2) dt`. With
  `r <= M / W` (M = max(a, b)) and Cauchy-Schwarz
  (`r^2 (w1/a^2 + w2/b^2) >= 1/W`), `dr <= (M - r0) dt`: the larger ray
  step. The same bound gives `dr > 0`, so two turns never cross. The law
  checks this on its own at the mid angle of each wedge.
- Containment: each move, the closing lap included, is clipped against the
  clearing region grown by the tolerance (`Region::clip_polyline`, the
  same clip as `Region::holds_path`). Any outside piece longer than the
  kernel tolerance refuses the guide (`SPIRAL_LEAVES`) at its first point.
  The clearing region already keeps the tool radius from the keep-out area
  (`region_build`), so no separate keep-out check is needed.
- A field jump above the step between two neighbour rays refuses the guide
  (`FIELD_JUMP`, stage `Guide`, at the ray), checked with the guide's own
  step (2.2: "the boundary field is not continuous").
- A field with gaps (`SPIRAL_NOT_STAR`, the confined opening spiral of
  control 4) gives an `Incomplete` verdict with the gaps of the field. The
  guide never says "done" for a piece that it does not cover. The fronts
  (b5) take the rest.
- Work bounds: at most 10 000 turns (`guide::MAX_TURNS`, the bound of the
  helix guide) and 4 000 000 points (`MAX_SPIRAL_POINTS`, about 64 MB; the
  controls need about 170 000), else `SPIRAL_TOO_LONG`. A start angle above
  1e6 rad in size is refused (`BAD_SPIRAL_INPUT`), as the end angle of a1
  is; a smaller one is reduced to one turn.
- The output is the guide's own 2D curve (`MorphSpiral`), in the order of
  the cut (counter-clockwise about S). It is not a `GuideSet`: the
  canonical form of an open curve there could reverse it, and the order
  stage sets the direction. The counter-clockwise law tests this curve
  (approved by the dispatcher). The a8 recipe makes the guide set.

**Why.**

- Design 3.1 gives the formula, 2.2 the output and the "never" list, and 6
  the controls. Decision 9: law tests, not byte-for-byte.
- Sampling on the rays keeps the law exact: the step of the controls is
  measured "on each of 3600 rays" (6), and these are the rays of the field.
- Prime Directive: a move that leaves the region, a jump that a spiral
  cannot follow, and an uncovered piece are each visible by name.

**Dropped.**

- A half-turn closing loop: the stale reading of Q2. It also leaves up to
  step / 2 = 0.8 mm of extra stock on half of the wall, which the a6 leave
  bound (0.205) refuses.
- A pinned 0.2 / 0.4 growth a quarter turn, or 11.5 turns for control 1:
  they are reference readings and are not the formula of the design.
- Interpolation of R between the rays: no rule is given, and the rays are
  exact.
- A `Family::Spiral` in `GuideSet` in this step: it would let the
  canonical form reverse the spiral, before any caller needs the set.

**Cost to change later.** Low. One module (`crates/pathkernel/src/guide/spiral.rs`)
and its law (`tests/laws/spiral_guide.rs`); no caller yet.
