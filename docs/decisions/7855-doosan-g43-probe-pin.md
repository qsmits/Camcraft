## #7855 - a pin of its own for the Doosan DNM post's `spendG43`

**Decided.**
- Answer the #7686 review finding (discussion_r4985384827) with a test only: `doosan_g43_z_word::a_probe_retreat_first_spends_the_g43_height` in `crates/post/tests/script_dialects/doosan_g43_z_word.rs`, the Doosan copy of `fanuc_g43_z_word::a_probe_retreat_first_spends_the_g43_height`. A probe retreat (`G91 G01 ... Z`) runs after the `G00 G43 H01 Z25.4` block and before the first X/Y traverse; the test asserts the traverse is preceded by `G00 Z25.4`.
- No change to `assets/posts/doosan-dnm.cps`: the review says the code is correct, and the new test passes on it. No golden changes.

**Why.** The audit of #7686 made `spendG43` return at once and every pin stayed green. The other motion hooks clear `g43Z` in `xyFirst`, so only a Z move that skips `xyFirst` (the probe retreat) depends on `spendG43`. With the early return, the new test goes red: the block before the traverse is `G90`, with no `G00 Z25.4`, so the traverse would run at the retreat's height.

**Considered and dropped.**
- Moving the Fanuc and Doosan G43 tests into one shared test over both posts: a wider change than the finding asks for, and the two posts' test helpers differ.

**Cost to change later.** One test function (24 lines) in one test file.
