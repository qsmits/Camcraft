## #7169 - Rotary Flow: the swept-ball refusal states the clearance it demands

**Decided (unattended):**
- The refusal of `prove_path` (`crates/motion/src/multiaxis/rotary_flow_guard.rs`) states the sweep's clearance, the clearance that the proof demands, and the parts of that demand: `... sweeps the ball 3.1850 mm off the part; the proof demands 3.1979 mm (ball 3.175, axis turn +0.0229) - no clear path is proved ...`.
- The ball part is always stated. The axis turn, the arc chord and the half-turn pivot are stated only when they add to the demand (a value above 0, or a value that is not finite). A straight move that holds its pose states only the ball.
- The ball part is the radius `r`. The oracle's float allowance `TOUCH` (1e-7 mm) is not stated: it is below the printed precision.
- A demand that is not finite (an arc read that is NaN) is stated as "the proof cannot read the clearance it demands", not as "NaN mm".
- The text is built in `rotary_flow_guard_sweep.rs` (`refusal`, `Demand`). `rotary_flow_guard.rs` stays below 400 lines.
- The proof does not change: the demand and its comparison are the same expressions. Only the drift is held in a local variable, so the text can state it.

**Why:** the old text stated only the ball radius. When the axis turn or the arc chord made the demand larger than the radius, a correct refusal said "3.1850 mm off the part, inside its 3.175 mm radius". The user could not find what to change.

**Dropped or left for later:**
- A different drift bound or densify step. The planner's side of the same report (the chord walk stands off by about one chord budget, so the guard's demand still refused each tolerance and ball size tried) is not part of this change. It was worked as its own PR, #7278 ("Rotary Flow splits a chord whose pose turns too far", `Refs #7169`, merged), which splits a chord whose pose turns too far so that its drift fits the guard. The readings are in the comments of #7169. At move 642 of the reporter's project the drift is 0.0229 mm on a 3.175 mm ball, which is a turn of about 13.8 degrees in one feed move. The issue says that a turn of about 9 degrees or more makes the bound correct, so this PR changes only the text.
- The words "inside its radius" when the clearance is below the radius. The demand states the same fact for each case, so one form is used.

**Cost to change later:** one function and the three pins in `rotary_flow_guard_tests.rs`.
