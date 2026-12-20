## #5811 - 2D Contour on open centre-line chains: the app marks the source open, and crossing law (a) stands down

**Decided (unattended, #5811):**
- A new field `open_centerline: bool` on `VerifyContext` (`camcraft-sim`), default `false`. When it is `true`, crossing law (a) (the Feed-Feed XY crossing check in `sim::verify::crossing`) returns no warnings. The other gouge laws still run.
- The app sets `open_centerline = true` only where every source chain of the 2D Contour is an open drawn run. The sketch route sets it when the plan has no region loops and at least one item. The selection route sets it when the selection has no closed loops and at least one open run. The contour_open route and the tilt arm keep `false`.
- The default is `false`, so every existing verdict is byte-identical. Only an open centre-line Contour changes.
- Safety holds. `section::judged(Mode::Boundary)` is true, so gouge laws (b) and (b2) and the stock check still run on an open centre-line Contour. Only the crossing law stands down.

**Why:** a 2D Contour on open centre-line chains (for example a figure-8) cuts a path that crosses itself by design. Crossing law (a) reads each Feed-Feed XY crossing as a fault and blocks the post. The verify input carries no chain or source information: `VerifyContext` has no open/closed flag, and a `Move` has no chain membership. So verify cannot tell an open centre-line run from a closed contour on its own. The app knows the source is open centre-lines, so the app must tell verify. This follows the plunge_stepdown discipline (#864): a new field, default off, that only the app sets where it is true.

**Dropped:**
- A full stand-down of `Mode::Boundary`. This would also silence real crossings in closed contour operations, where a crossing is a real fault.
- Downgrading `Crossing` to a non-blocking warning. This would change `blocks_post` for every mode and let a real crossing through silently, against the Prime Directive.
- Threading chain or source information into `Toolpath` or `Move`. Too invasive for the signal needed; one `VerifyContext` flag is the smallest change.

**Cost to change later:** low. One field and one stand-down condition; removing them restores the old behaviour. The pinning tests (`crossing_open_centerline`) pin both directions: an open centre-line crossing is not a hold, and the same crossing under a plain boundary still reports.