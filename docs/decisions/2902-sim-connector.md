## #2902 - Keep one logical connector per operation with clearance-height legs

**What was decided.**
1. Keep one logical `Seg` in `Script::segs` and one entry in `Script::connectors` per inter-operation connector, storing its axis-separated `ConnectorLeg` sequence (`Z` lift, `X/Y` traverse, `Z` drop) in `Script::connector_paths` (`BTreeMap<usize, Vec<ConnectorLeg>>`) inside `crates/sim/src/sim_connector.rs`, exposed via `Script::connector_legs(seg)`.
2. Route each connector through `prev.z.max(path_start.z).max(prev_open_z)`, where `prev_open_z` is the previous operation's cached opening Z (`Toolpath::start().z`).
3. Update `sim_finite_tests::connectors_that_sum_past_finite_time_stop_the_build` to `z = 1e305` (`1.26e308 s` finite for two ops, overflowing on the third) and add `connector_legs_that_sum_past_finite_time_stop_the_build` pinning the two-op `(0, 0, 1e306) -> (2e306, 0, 0)` leg-sum overflow (`1.2e308 + 0.6e308 > f64::MAX`).

**Why.**
- `play_head::progress`, `PlayIndex::index_at`, `PlayIndex::position_at`, and `play_tests` (`163`, `215`, `255`) rely on one connector segment per operation so playback cuts nothing during any air leg and never shifts subsequent move indices.
- `Toolpath` carries no dedicated clearance field; generated upright paths open at their clearance plane (`Toolpath::seat_approach`), so `t.start().z` captures the higher cached opening/clearance height without coupling `camcraft-sim` to ECS or mixing stale paths with edited height parameters.
- Under sequential XY + Z legs, `1.2e308 + 0.6e308` exceeds `f64::MAX` in two ops rather than three (the two-path overflow case noted in `#5675`).

**Considered and dropped.**
- Emitting multiple `Seg` entries per connector in `Script::segs`, which broke segment caps, `play_tests`, and playback move alignment.
- Routing only to `prev.z.max(path_start.z)`, which left equal-Z or low-start connectors traversing at cutting depth.
- Timing a multi-leg connector via `max` rather than summing its legs, which would under-report traverse time and disagree with `Script::at` leg speeds.

**Cost to change later.**
Low and localized to `crates/sim/src/sim_connector.rs` and `crates/sim/src/sim.rs`.
