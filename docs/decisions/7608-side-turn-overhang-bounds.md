## #7608 - boundary cells on non-multiple side-turn blanks clip to the blank bounds

**Decided.**
- `Body::history_xy_bounds` and cell-footprint XY clipping helpers on `Body` (in `crates/sim/src/stock_sim/carry_bounds.rs`) clip occupied column footprints `[c - 0.5 * cell, c + 0.5 * cell]` against finite `History::bounds()` XY limits:
  - `Body::volume` keeps exact `cell * cell` area for interior columns whose full cell lies within `[bx0, bx1] x [by0, by1]`, and multiplies boundary column heights by the clipped overlap area `wx * wy`.
  - `Body::bounds` clamps each column's XY footprint `[c.x - 0.5 * cell, c.x + 0.5 * cell]` and `[c.y - 0.5 * cell, c.y + 0.5 * cell]` to `[bx0, bx1]` and `[by0, by1]` (skipping zero-overlap columns).
  - `Body::holding_bounds` clamps the returned `(lo.x, lo.y)` / `(hi.x, hi.y)` edges to `history_xy_bounds()` so outward bisection at interior walls (`#7396`) stays unchanged while blank perimeter edges never stick out.
- `history_xy_bounds` checks `h.lo.is_finite() && h.hi.is_finite()` before calling `h.bounds()` so non-finite floor heights never produce `NaN` through `0.0 * inf` in `Frame::apply`.
- `History::read` keeps its centered lattice origin `(x0, y0)` unchanged.

**Why.** When a carried blank dimension is not an exact multiple of the dexel cell (`0.396875` mm on standard setups), the centered grid extends up to half a cell outside the declared blank on both ends. Operations that machine the interior away and leave thin boundary slivers then step onto those overhanging cells in a side turn, inflating carried `volume()` by full outer column areas (`+49.7 mm^3` on a `48.60 x 29.50 x 28.15` mm block) and reporting incoming/holding XY boxes larger than the blank.

**Considered and dropped.**
- Shrinking the dexel lattice itself inside `History::read`: breaks aligned-slab boundary coverage and shifts column centers away from interior faces (`a_face_inside_a_slab_counts_the_slab_whole`).
- Clamping only `Body::bounds` and leaving `Body::volume` unclipped: would leave incoming stock volume above the blank volume whenever boundary slivers remain.

**Cost to change later.** Three small helpers (`history_xy_bounds`, `clipped_cell_xy`, `cell_area`) plus the edge clamp in `Body::holding_bounds` inside `crates/sim/src/stock_sim/carry_bounds.rs`, and the two readers (`Body::volume` and `Body::bounds`) in `crates/sim/src/stock_sim/carry.rs`.
