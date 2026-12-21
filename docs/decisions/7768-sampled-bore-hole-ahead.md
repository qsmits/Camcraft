## #7768 - The sampled Bore programs drill a hole ahead of the bar

**What was decided.** `sampled_program` in
`crates/app/tests/through_drill_counterbore/geometry_credit.rs` makes a
drilling operation before each `ToolKind::Bore` program. The drill radius is
0.25 mm less than the bar radius, and the sampled centre follows the drill
radius. The ignored test `single_setup_property_sample` writes its comparison
file only when `CAMCRAFT_6545_VERDICT_FILE` names one.

**Why.** The bar law of #7547 refuses a bar with no hole ahead of it, and the
stock of this fixture is a solid block. A drill of the bar's own size cuts the
whole wall, and then the bar cuts air (the finding on PR #7763). The smallest
tool sets the lattice cell, so the centre must follow the drill. With the
smaller drill, 16 of the 24 Bore programs have the chord credit and 13 are
refused as a gouge. With the bar operation removed, the two counts are 0.
Without the environment variable the test stopped before its first program,
so the command in the issue could not pass.

**What was considered and dropped.** Skip the Bore programs: dropped, because
the sample then does not cover the boring bar. A change of the gate plan:
dropped, because the issue excludes it.

**What it costs to change later.** Little: one test file. The drill takes no
value from the random sequence, so the other 72 programs do not change. A
comparison of two revisions needs this fixture on the two sides.
