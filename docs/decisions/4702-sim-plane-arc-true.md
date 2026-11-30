## #4702 - Stock engines read a chorded arc within 1 um of the true arc

**What was decided.** One helper, `stock_sim::arc_true`, gives the chords of
each arc that a stock engine does not sweep exactly. The chords stand at most
`ARC_SAG` = 0.001 mm inside the true arc. The helper uses the engine's own
chord tolerance only when that tolerance is finer. These sites call it:

- the column engine: `Dexel::subtract`, `subtract_ball`, `subtract_cone`,
  `subtract_bull` (XZ / YZ arcs);
- the envelope scan: the XZ / YZ arm and the posed arm of `center_segs`;
- the field engine: `field_cut::chords` (XZ / YZ arcs, and an XY arc of a
  tilted pose or a lathe tool), with its users `carry_history` and
  `carry_profile`;
- the bounds of a carried cut: `carry_boundary_prune::cut_current_bounds`,
  so that the bounds contain the same chords that the cut uses.

**Why.** The engines chorded an XZ / YZ arc at a lattice tolerance: a quarter
of a cell (columns, field) or a quarter of the scan tolerance. The floor stood
a chord sagitta above the true bottom of the arc. A gouge of that size was not
cut and not measured: 0.2 mm on a 1 mm cell, and a 0.11 mm gouge read 0.09 mm
below a 0.1078 mm finish gate. The lattice tolerance is a rule for what the
lattice shows. It is not a rule for where the tool goes.

**Why 1 um.** The bound is two decades below the finish gouge gates and at the
resolution of a posted coordinate. A lead arc of 3 mm radius gets about 30
chords for each quarter turn. The quick gate and the heavy lanes show no cost
problem.

**Considered and dropped.**

- An exact sweep of an XZ / YZ arc in each engine (as `dexel_arc`, `scan_arc`
  and `field_arc` do for XY arcs). This is three new algorithms under the
  safety floor. The issue permits subdivision with a small sagitta bound.
- A change to `Move::segments3` or to `chord_tol` of the callers. Other crates
  use `segments3` for other laws, and the cell tolerance has other readers.
- Chords that stand outside the arc (circumscribed). They hide no gouge, but
  they report a false gouge on the convex side.
- The bound only for XZ / YZ arcs. The posed scan arm and the field's XY
  fallback read chords with the same defect, so the rule is for each chorded
  arc.

**Known limit.** `Move::segments3` keeps at most 1024 chords for one arc
(`MAX_ARC_CHORDS`). One arc that needs more keeps the sagitta of the cap,
`r (1 - cos(sweep / 2048))`. A full turn of 210 mm radius is the first case.
A half turn of 1 m radius reads 1.2 um.

**Cost to change later.** `ARC_SAG` is one constant. An exact sweep can
replace the helper one engine at a time; the pins in
`crates/sim/tests/stock_engines/arc_plane_true.rs` hold for the two forms.
