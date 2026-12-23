## #7990 - The hairpin stage reads each stroke one more time against the final plan

**Decided.**

- After the last stroke is made, the stage reads each stroke against the paths
  that are in the final plan (`load::over`, the same reading and the same
  limits as before). A point above its limit refuses the plan with
  `HAIRPIN_LOAD`, with the point and the fix text of the first reading.
- The reading is in `HairpinPlan::checked` (`crates/pathkernel/src/hairpin/plan.rs`).
  The list of the plan is private to that file, so no code of the stage can
  make a plan without the reading.
- The retry is one function (`retry` in `hairpin/mod.rs`). It gives the fit the
  list without the biarc that the retry drops, and it keeps that same list when
  the fit passes. The stored list is borrowed during the fit, so a retry call
  that reads `&strokes` does not compile.

**Why.**

- A stroke is accepted against the strokes of its time. On a front with two
  branches, the first branch can pass because of the biarc of the stroke that
  the second branch follows. The retry of the second branch then drops that
  biarc. PR #7982 (#7939) closed this for the stroke that the retry follows,
  and not for the other strokes.
- One reading at the end is one rule for each order of the retries. It does not
  need to know which biarcs can still be dropped.
- A refusal is the safe result: the alternative is a plan with a cut above the
  depth limit.

**Dropped.**

- A view without each biarc that a later retry can drop: it refuses plans that
  are in the limits, because most of these biarcs stay.
- A new fit of the stroke that fails the last reading: its return and its biarc
  are the start of the strokes after it, so the plan starts again from there.
  No input is known that needs this.

**Not known.** No pocket is known that reaches the new refusal. The pinning
tests make the case from data.

**Cost to change later.** Low. One function and its tests.
