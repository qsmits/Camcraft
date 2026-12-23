## #8207 - Leaning plunge chains claim contact only at their final end, and failing moves report exact part distance

**What was decided.** In `posed_contact` (`crates/sim/src/verify/contact.rs`),
skip a `MoveKind::Plunge` move when the next move is a connected
`MoveKind::Plunge` (`n.from.is_finite() && n.to.is_finite()` and
`(n.from - m.to).dot(n.from - m.to) <= 1e-12`). Only the final piece of a
plunge chain claims ball contact at its endpoint. When a leaning move fails
the gate and is not excused by the shank escape, compute the reported rest gap
with `brute(c, facets) - r` over all part triangles instead of keeping the finite
`Grid::dist_within` reading.

**Why.** Holder-tilt splitting divides one leaning entry plunge into consecutive
pieces of about 1 mm. Judging intermediate endpoints convicts air travel above
the part. Separately, `Grid::build` sets the cell width to `r + gate`; a floor
triangle inside the 3x3 XY neighborhood returns a finite `gap` even when a
closer wall lies outside those cells. Running `brute` only on the failing move
keeps passing checks fast while reporting the true nearest distance to the
part.

**Dropped.** Adding entry-phase state across moves (harder to follow and no
safer than checking the connected successor), or enlarging the spatial grid
cells (slows every passing query across large meshes).

**Cost to change.** Local to `posed_contact` in
`crates/sim/src/verify/contact.rs`.
