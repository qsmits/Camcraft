## #5823 - Multi-Axis Deburr: judge posed moves against other kept parts

**Decided.** Multi-Axis Deburr no longer refuses a setup because it holds another kept part. The solid collision law judges each move against the other kept parts, at generation and again at the live post check. A path that enters another part is generated, verify reports the hit with `blocks_post`, and the post refuses it by the name of the operation. For a part that was added or moved after generation, the refusal also names the part. This reverses "Separate kept parts (PR #3283 safety review)" in `RECOMMENDED.md`. That entry stays as the record of the old choice.

**Where it is decided.** `crates/app/src/operation/generate.rs` (the `MultiAxisDeburr` arm has no refusal, and the shared `contain_into` calls judge `keep_parts` and `neighbour_parts`) and `crates/app/src/operation/kept_rejudge.rs` (`part_problem` has no branch for this kind).

**Why.** The old entry refused because the posed cone and entry sweep guards read only the source mesh, and the column stock simulation does not judge posed moves. Both facts are still true, but neither guard has to give this verdict. `verify::solid_hits_threaded` (`crates/sim/src/verify/solid.rs`) gives it:
- It reads each move in the move's own pose, not upright.
- Where the pose changes along a move, it also reads the poses between the two ends (`verify/midpose.rs`), in steps of at most 0.5 mm of travel at the far end of the stack, up to 4096 steps for each piece of the move.
- It judges the cutting edge, the shank and the holder, on cutting moves and on rapids.

The old refusal also stopped a setup whose other part is far from the tool, so it refused correct output.

**Unchanged.** The source model still supplies the edges. Other parts get no chamfer allowance: the edge may not cut them. The stock must still be the source model ("Stock proof (PR #3283 safety review)").

**Dropped.**
- Keep the blanket refusal. It is safe, but it refuses a clear path for a part that the tool never reaches.
- Add a second posed sweep for this kind only. The solid law already reads the pose, and two laws for one question can disagree.
- Steer the tool around other parts. The pose search still reads the source model and the fixtures only, so a hit on another part is refused and not avoided. That is a feature with its own tests, not part of this fix.

**Limit.** Between two poses the law samples: the turn inside one step is not swept exactly. This is the stated limit of the solid law for each kind that uses it.

**Cost to change.** Small. To refuse again, put back the check in the `MultiAxisDeburr` arm and the branch in `part_problem`. The tests in `crates/app/tests/mcp_multiaxis_deburr/kept_parts.rs` pin the present behaviour.
