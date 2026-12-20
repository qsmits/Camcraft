## #7384 - Drop zero-ignored heavy targets from planning and report 0-test `--ignored` runs as `SKIP`

- **Decided:**
  1. Treat `#[path = "..."] mod ...;` declarations already resolved by `crates::sources_and_missing` as resolved rather than conservatively forcing every suite with `#[path` into heavy planning; only unconsumed, multiline, or inline `#[path` attributes mark `unsure` (`missing > 0`).
  2. Strip comments and string literals before scanning for `#[ignore`, `#[cfg_attr(..., ignore...)]`, `include!`, or `#[cfg_attr(..., path...)]`, instead of matching bare `"ignore"` substrings.
  3. Inspect `--ignored` test output in `exec::Run::execute` and `heavy_covers::record`: when a passing non-`expect_fail` `--ignored` run reports zero `passed` and zero `failed` tests, rewrite its note to `SKIPPED (0 tests selected: not a pass)` and print `SKIP` instead of `ok`.
- **Why:** Reached suites with 0 `#[ignore]` tests (such as `app heavy: mcp_setup`, which uses `#[path = "setups/..."]`, and `motion heavy: holes`, which mentions `ignore` in comments/names) were either planned unnecessarily or could pass as `ok` while executing 0 tests. Checking comments/strings + resolved `#[path` removes false plans while the runtime `SKIP` guard catches any remaining empty `--ignored` target (including pinned `--lib`/`--bins`/`--doc` lanes or macro-generated files).
- **Considered and dropped:** Dropping `--lib`, `--bins`, and `--doc` heavy targets unconditionally when no `#[ignore]` appears in raw text; rejected because existing gate-map and plan contracts intentionally pin those targets, and macro/included modules can hide `#[ignore]` tests until runtime.
- **Cost to change later:** Low; contained in `xtask/src/{suites,plan,exec,gpu_report,heavy_covers}.rs` with unit tests.
