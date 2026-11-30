## #5004 - Rotary Offset: the app pins follow the #4975 ladder

**What was decided.** PR #4982 (decision 4975) removed the Rotary Offset
level over the stock skin. It did not update two default-suite tests in
`crates/app/tests/`. They pinned the old ladder and made `main` red. The
two tests were run on `main` (c8a6c571a) and read level by level.

- `rotary_offset_peels_the_wrap_ladder_and_verifies_clean` (r6.2 bar,
  stepdown 0.5, leave 0.5): the status is `Ok` and the warnings are
  empty. The cut levels (tool tip rho) are 6.2 (479 moves) and 5.7 (468
  moves). Before: 6.7, 6.2 and 5.7. The pin `hi > 6.5` becomes
  `6.0 < hi <= 6.2`: no level over the stock skin. The ladder assert
  `hi - lo > 0.5` gets a 1e-6 tolerance, because the two levels are now
  exactly one stepdown apart.
- `a_rough_over_an_oversized_bar_peels_from_the_stock_radius`: the d20
  bar and the d12.4 bar verify with no blocking finding and no warning.
  The d12.4 bar count goes from 1606 to 1031 moves. The d20 bar has 6499
  moves (under the 9000 bound).

The verify asserts stay as they were. No generator code changed.

**Considered and dropped.**

- Fix the generator. Dropped: each verify verdict is clean, no level is
  in the stock, and the lowest tip keeps the leave. The change is the
  one that decision 4975 asked for.
- Mark the tests known-fail. Dropped: the output is correct, so the pins
  are stale and not a known failure.

**Open point.** The top level of the r6.2 bar now has its tip on the
stock skin (rho 6.2), and the d20 bar keeps a level at rho 10.0. Decision
4975 says that a plane on the skin cuts air (#2004). This level cuts no
stock, so it is not a safety defect. A follow-up issue records it.

**Cost to change later.** Low. If the ladder drops the skin level, the
`hi` bound and the 1031 count re-pin.
