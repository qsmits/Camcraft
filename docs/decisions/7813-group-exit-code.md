## #7813 - A grouped test process with a non-zero exit is red, with a stated reason

**Decided.** `split` in `xtask/src/quick_split.rs` names the case "non-zero exit code,
complete result line, no FAILED line" in the `error: gate group:` line: `exit code <n>
after a complete result line`. Each member of the group is red. A test pins it for four
exit codes, and pins that exit code 0 with the same log stays green.

**Why.** On the merged head, the rule `(code == 0) == (failed == 0)` already made each
member red in this case, but the log said "its result is not of one step", which is
wrong. The reason must say what happened, so that a person can find a signal or an
out-of-memory kill in teardown.

**Dropped.** A new `code` field on `Done` (six construction sites, `exec.rs` is over
400 lines). The reason line therefore shows 1 for each non-zero exit; the row note keeps
the real code or signal (`exit_status::note`).

**Cost to change.** Revert one match arm and the test.
