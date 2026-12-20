## #3705 - 2D Adaptive with Do not touch: the Spiral method reports the area that stays uncut

**What was decided.**

- The Spiral method with a keep-out adds one note: `Do not touch (<items>): about X mm2 (Y %) of the region next to the items stays uncut - a following operation must clear it`. X is the area that the tool reaches without the keep-out minus the area that it reaches with it. Each area is the cutter-centre area grown by the tool radius. Y is X as a share of the first area. The note shows above the Trochoidal method's own threshold (`REST_NOTE`, 0.5 %).
- The full-segment check of `confined` and the split of `do_not_touch.rs` came to `main` with PR #6844. At the merge of `main`, this PR keeps that version and drops its own copy of the two (`run_outside`, `do_not_touch_marks.rs`). Its pinning test of the check stays: it also reads the height of the refused point.

**Why.** The issue asks for a measured clearance assert, a blocked post in the no-room test and the Spiral note. Two copies of one safety check can drift apart, so only the copy of `main` stays.

**Considered and dropped.**

- A Spiral note in the Trochoidal wording ("outside the cutter's reach"). The Spiral area is the keep-out's loss, not the reach of a lane, so the note names the items.

**Cost to change later.** Low. The note is one block in `adaptive_avoid.rs`.
