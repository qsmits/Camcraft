## #6978 - Waterjet lead-plan stamps read each number to 1e-9

**Decided.** The stamps of `waterjet::lead_plan_tests` (motion) hash the
`Debug` text of each cut with each decimal number read to the nearest
1e-9 (`compat_fixtures::rounded`, `compat_fixtures::stamp`), not the full
text. A value that rounds to zero reads `0`, whatever its sign. Words,
integers and the rest of the text stay as they are. The 16 + 1 stamps
were recorded again on main d14c28c75. There the full-text stamps of the
code before #5107 still matched, so the new stamps stand for the same
code. The test keeps its name,
`the_default_plan_cuts_each_earlier_file_byte_for_byte`, because the
#5107 decision cites it. The new test
`a_last_bit_change_keeps_the_stamp_and_a_micrometre_does_not`, next to
the helper in `compat_fixtures.rs`, pins it. Test code only; the
product output does not change.

This loosens the pin that the #5107 decision records ("compared byte for
byte") to each number at 1e-9. That is the issue's own recommended fix.
1e-9 mm is still about six orders finer than the coordinates the post
writes (`waterjet-iso.cps` `fu`: three decimals in mm, four in inch).

**Why.** On macOS arm64 the `auto tabs g41` stamp differs from Linux.
The probable cause is a last-bit difference of `hypot` between Apple's
libm and glibc: `sheet::ring::dist` is `hypot`, and its sum places the
automatic tabs (`sheet::arclen::ArcRing`). The evidence is a Linux
simulation only: with `dist` changed to `sqrt(dx*dx + dy*dy)`, which
differs from glibc's `hypot` in the last bit for some inputs, a probe
over every case (not stopping at the first) shows that of the 17 old
full-text stamps only `auto tabs g41` changes (6 of its 1812 numbers,
by at most 2.2e-16), and the new stamps all hold. That is the first
case that fails on the Mac. Other calls (`sin`, `cos`, `atan2`) may also
differ there. No Mac was available, so the new stamps are recorded on
Linux only.

**Dropped.**
- A tolerance compare of the moves (the issue's other option). It has no
  rounding edge, but it needs the expected moves stored as data in place
  of one hash per case. Rounding keeps the stamp in the same form as
  before. Left risk: a value whose noise lands on a 1e-9 rounding edge
  still flips the stamp. For a value off by one ulp the chance is
  ulp(value) / 1e-9: about 2.2e-7 near 1 mm, 1.4e-5 near 100 mm, at
  most 1.2e-4 below 1024 mm. A probe over the 17 recorded texts found
  the nearest number to a rounding edge 4e-3 of a unit away, far more
  than the noise, so no recorded stamp sits near a flip.
- Making the output the same to the last bit on every platform. The
  waterjet and sheet code also call `sin`, `cos`, `atan2`, `acos` and
  `tan`; each would need its own replacement. A follow-up could replace
  `hypot` in `ring::dist` with the square root of the sum of squares,
  but that changes the Linux output by ulps, so it is its own PR.
- Renaming the test to drop "byte_for_byte".

**Open.** The issue asks for the stamps to be checked on Linux and on
macOS. Only Linux was done; no macOS run exists. The merge waits for a
macOS arm64 run of
`cargo test -p camcraft-motion --lib waterjet::lead_plan_tests` by the
Mac lane or a maintainer, recorded here. `hypot` is the probable cause,
not proven on macOS. The Linux runs show only that the stamps tolerate
a last-bit change (`ring::dist` as `sqrt(dx*dx + dy*dy)` in place of
`hypot` stays green) and still catch a real fault (`ring::dist` + 1e-7
mm and a 0.1 % longer default lead each turn the stamp test red).

**Cost to change.** Low: two test files in `crates/motion/src/waterjet/`.
A tolerance compare later would replace `stamp` and the `BEFORE` table.
