## #9065 - the mesh-judged fixture warning pinned in both posts

**What was decided.** The pinning test reuses the proven flipped-hat document
of `crates/app/tests/carried_fixture_mesh_error.rs` (#8432/#8467): Setup1
states 56 x 56 x 10 stock and carries no op; Setup2 carries that stock (no
SetStock of its own), sets the "Probe work offset" and contours the part's
sides from Z 4 up, leaving the 56 x 56 brim at Z 0..4; Setup3 is turned over
on soft jaws (half 25.05, floor 0.0) whose mesh error is recorded as 0.1 mm,
so the flip stands the brim at Z 6..10, clear of the nest walls. After the
probe command the program is regenerated, so the probe's own operation
(ProbeWCS1) carries a path like the proven probe documents.

**Why.** The issue's document sketch (Setup1 with a stock of 8 mm; Setup2
stating a stock of 10 mm) never reaches the posts as written: a restated
full box stock with a stock-referenced contour machines nothing, so Setup3
enters with the intact box and the post gate refuses the document with
FIXTURE_IN_CARRIED ("5.00 mm deep") before either post line runs. The proven
pattern is established behaviour of the two fixture tests that ship, so the
new test pins the post routing only, not new geometry assumptions.

**Considered and dropped.** (a) The issue sketch as written - refused by the
carried-fixture gate, evidence above. (b) Soft jaws with a floor of 0.15 -
refused by the gate; the 0.1 mm recorded error is the accepted boundary the
warning names. (c) Without the RegenerateProgram call - the probe operation
has no toolpath and the post refuses "no toolpath yet - generate it first".

**Cost to change later.** The test is the pin: if a later merge loses either
`posting_mesh_judged::texts(..)` call (in `posting_per_op.rs` or
`posting_mounts.rs`), the test goes red by design - each warning is asserted
in exactly its own file, and the other op files and mounts are asserted
clean.