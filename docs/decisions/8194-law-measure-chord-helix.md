## #8194 - Law measure: read a helix posted as chords, with the tool radius

**Decided:** port the entry reading of the law measure from
`side/path-kernel` to `main`. `Open::close(stock, tool_r)` reads a run of
straight descending feeds whose points lie on one circle of radius
`tool_r` or less as a helix, not as a ramp. The source is commit
8e7778c641 ("order second choices after all first choices", #4619), with
the later rename 5b7c1fcb03. The issue named 22756f5b7a; that commit is the
over-count snap of #4606, which is on `main` already.

**Why:** on `main` the measure reads a helix only from a move with an arc.
The kernel posts its helix as straight chords (#4619), so an asked helix
that the kernel posts is read as a ramp: law L4 counts it as a substitute.
The new test `measure_units::a_helix_posted_as_chords_reads_as_a_helix_and_a_ramp_as_a_ramp`
is red on `main` (`left: [(Ramp, Solid)]`, `right: [(Helix, Solid)]`). The
tool radius keeps a ramp along a circular wall wider than the tool a ramp
(the old 2D Contour pins).

**Readings that move:** none in `camcraft-motion --test kernel_laws` on
`main`: each of its 35 tests prints the same readings before and after. The
old planner posts its helix as an arc, so its pins do not move.

**Dropped:** `law_measure/flat_circle.rs` of the side branch. It reads the
flat circles after the exact helix for the verifier crossings of #7494 and
has no user on `main` yet; it comes with that work.

**Cost to change later:** test helpers only. A different circle tolerance
or radius cap changes the entry kinds that the law tests read, not the
planner output.
