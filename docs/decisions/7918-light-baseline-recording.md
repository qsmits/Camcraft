## #7918 - re-record the stale fig8 light-lane baselines after the sided ring-arc fix

**What was decided**

1. **The four pinned fig8 readings rows update to the current output of main.** Only the `over` engagement count moved: 2D Adaptive Inside `over 36` to `over 61`, Outside `over 27` to `over 36`; 2D Offset Inside `over 125` to `over 185`, Outside `over 85` to `over 104`. Every other token of every row (lifts, named, re, cross, leave, entry, worst, full, fallback, and the broken-law column) is byte-identical to the old row.
2. **The cause is the sided ring-arc fit of #7288** (issue #7126, `docs/decisions/7126-ring-arc-side.md`). Its own diff re-recorded `kernel_adaptive_inside.cl`, `kernel_adaptive_outside.cl`, all eight `offset2d_dogbone_*.cl` goldens, `pocket_rest_corners.cl` and `pocket_band_auto.cl` — the same three output families the fig8 light-lane tests read. The fig8 pocket baseline goldens (`kernel_pocket2d_fig8_waterline_auto.cl`: 6297 moves recorded, 6000 generated; the fitted-arc note moves from "of 25 fitted arcs" to "of 46 fitted arcs" with exact arc centres) re-record in the paired follow-up, with the macOS arm64 files of the same PR.
3. **The x86_64 and macOS arm64 golden files re-record in one PR.** `golden_arch` proves on every platform that the pair holds the same toolpath; the arc note moves, so re-recording one platform alone turns that test red everywhere.

**Why**

- The light lane of main is red on three baseline tests. The tests are pins of the generated toolpath; the drift comes from an intended, reviewed safety fix: the two-sided ring-arc fit let an arc pass up to half of the fit tolerance toward the wall, a real overcut held as a gouge at stock-leave 0 (4 µm measured); the sided fit keeps the ring within 0.0003 mm ("fix the path, not the check"). The old baselines pinned the unsafe path.
- The fig8 baseline and readings tests are `#[ignore]`d (heavy and light lanes), so the PR gates of #7288 never ran them; the drift surfaced only in the light lane of main.
- The maintainer's condition of 2026-12-20: re-record a golden only after showing the new readings are correct. The evidence: the readings rows differ in the `over` count only; the worst engagement is unchanged (170/175/180), so the load bound holds; the golden diff shows exact arc centres (for example `I-47500 J-35000`) and the same warning kinds at shifted move indices; the decision doc of #7126 pins the new behaviour with `ring_arcs_in_a_small_curved_pocket_touch_the_wall_without_a_finding`.

**What was considered and dropped**

- **Restore the planner to the old readings**: dropped. The old output pinned the overcut path; the fix is intended and reviewed.
- **Re-record the x86_64 golden alone**: dropped. `golden_arch` compares the pair on every platform and the arc note moves; one side alone is red everywhere.
- **Per-commit empirical bisect of the drift**: blocked on this host. Commits older than the window do not compile under rustc 1.100.0 (`E0275`, overflow evaluating `Option<&mcp::tools::Tool>: Freeze` in the camcraft-app lib; the repository pins no toolchain file). The attribution therefore rests on #7288's own golden re-records (direct record) plus path analysis: #7161 is test-only, #7740 is a doc-only change, #6512 and #7259 add notes only, and #7612 passes `thin_stock = None` for `PassStart::Inside` and documents non-thin Auto as byte-identical.
- **Change the law-measure snap or tolerance to match the old counts**: dropped. The measurement infrastructure (`motion/tests/common/law_measure/`) has no change in the window; the readings moved because the path moved.

**What it would cost to change later**

These pins are byte-exact against the generated toolpath. Every intended output change re-stales the light lane until the re-record, and a golden re-record needs a macOS arm64 session and ships both platform files in one PR. The mechanism and the regeneration command are documented in the header of each test file.