## #4605 - A continuous feed-per-tooth diameter scale

**Decided:** `fz_scale` is piecewise linear through (0, 0), (3, 0.25), (6, 0.5), (10, 1.0), (12, 1.0), (20, 1.4) and
(32, 1.8), and 1.8 above 32 mm. A diameter that is not positive and finite gives 0.

**Why:**
- The former five bands jumped at 3, 6, 12 and 20 mm. At 6 mm the jump was 2x, so a 6.35 mm cutter got the chip load
  of a 10 mm cutter. A suggestion that is too high for a small cutter can break it.
- Machinery's Handbook, 31st ed., "Speeds and Feeds for Milling", Table 15a, gives end-mill feed per tooth that rises
  with the cutter diameter, with no steps.
- The table's rows state the 10 mm feed per tooth, so the scale is exactly 1.0 at 10 mm.
- No diameter gets a higher factor than before (a test checks a 0.01 mm grid to 50 mm). The fix can only slow a
  suggestion, never speed it up. Between the knots the factor is lower than the old band (for example 0.75 at 8 mm
  where the band said 1.0, and 1.2 at 16 mm where it said 1.4).

**Dropped:**
- A power law `(d / 10)^p`. It cannot be 1.0 at 10 mm and also stay at or below the old band at 12 mm
  (`1.2^p > 1` for every `p > 0`).
- A smooth spline through the knots. It can overshoot the old band between the knots, and the straight lines already
  remove the jump.

**Cost to change later:** one function and its unit tests (`crates/tools/src/cutting_fz_tests.rs`). New factors from
better data keep the same four checks: continuous, monotone, 1.0 at 10 mm, and a stated bound.
