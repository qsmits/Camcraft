## #7659 - A counterbore pilot is refused in a boring bar's rounded corner

**Decided.** In `rest::drills_ahead`, when `0 < corner <= radius`, the credited `cone` is `base.max(corner / radius)` (with `base = a.cone.unwrap_or(STANDARD_POINT_COT)` when not flat-bottomed). Oversize corners (`corner > radius`) keep `cone: None` with moves raised by `corner`. In `setup_sheet::predrilled::drilled_ahead`, corners larger than `radius * rest::STANDARD_POINT_COT` lift the reported hole floor by `corner`, matching the threshold where the 118-degree point stops bounding the nose arc.

**Why.** Near the wall, a boring bar nose radius larger than `radius * STANDARD_POINT_COT` (~0.601 * radius) leaves stock higher than the 118-degree point cone, so `operation::bore_ahead` accepted a D7.9 counterbore pilot into the corner of a D8 bar with a 3 mm or 4 mm nose. Because the nose arc on `[radius - corner, radius]` is convex, the secant line from `(0, tip)` to `(radius, tip + corner)` of slope `corner / radius` lies at or above the arc everywhere inside the bore.

**Considered and dropped.** Raising `drills_ahead` moves by `corner` for all `corner > radius * STANDARD_POINT_COT`: equally safe against the arc, but it raises the axis credit too and blocks smaller pilots (such as D6.0 under a D8 bar with a 3 mm nose) that clear the flat floor. Also checked `bore_ahead::open_to`: its `drilled_radius` check already overrides coarse dexel cells cleanly once `drills_ahead` supplies the `corner / radius` cone.

**Cost to change later.** Low. `rest::pilots` and `setup_sheet::predrilled` share `rest::STANDARD_POINT_COT`; changing the cone formula touches only `rest::drills_ahead`.
