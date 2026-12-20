## #5568 - Adaptive benchmark: the two parts are pinned first; no planner law changes in this PR

**What was decided.** This PR adds the two benchmark parts of #5568 (an
open-ended slot, two bosses) as fixtures and pinning tests in
`camcraft-motion`. It changes no planner code. Each run of the issue that
falls back to Offset rings today is a test with the known-fail marker of
#5568. Each test first asserts what must not move: the part is cut, the
path verifies clean, and each fallback is said with its reason. The PR
uses `Refs #5568`. The issue stays open.

**Why.** The run reproduced each fallback and then looked for the cause
of each one. None of the five has a small, safe fix:

The fixtures use the dimensions of the issue text. The exact models of
the issue are not in the repository, so two readings differ in their
text (rows 1 and 4). The 3D rows give the texts and the numbers of the
issue. Times in release on `main` (`2102d7be8`): open slot spiral 3.7 s,
trochoidal 11.1 s (plans, no fallback), 3D Pocket 17.5 s; two bosses
spiral 0.3 s, 3D Pocket 9.8 s. On PR #5898 head `1bc4fc3df6` (`main`
`92b56d80b`), two bosses trochoidal took 23.1 s (was 51.3 s on
`2102d7be8`).

| Run | Reading on main | Cause | Code |
|---|---|---|---|
| Open slot, 2D Adaptive spiral | Offset rings: "would post 135573 moves (over 120000)" (the issue's part: "9 passes a level by retract hops") | The growth spiral goes round the whole cleared area on each revolution. In a slot the wall runs are lifted and split, so the plan has many moves and many passes. The result sits on the limit of the move law and the hop law | `machining2d/pocket_hsm.rs` `over_budget`; `adaptive/grow.rs` `grow`; `adaptive/lift.rs` `travel` |
| Open slot, 3D Pocket adaptive | Offset rings on 3 levels: "~600.5 k outline vertices processed (limit 600 k)" after 84 revolutions | The same spiral, one plan for each level. The slot needs about 85 revolutions, which is about 605 k vertices: 1 percent over the geometry law | `adaptive/budget.rs` `Work::over` (law 3); `adaptive/grow.rs:163` |
| Two bosses, 2D Adaptive spiral | Offset rings: "a channel 36.4 mm wide and ~210 mm long ... too narrow and long to plan" | The area round two islands is no star cell. One growth spiral round both islands needs 80 revolutions of a 420 mm ring. The up-front law refuses it | `adaptive/grow.rs:124-131`; `adaptive/budget.rs` `least_work`, `too_long` |
| Two bosses, 2D Adaptive trochoidal | Plans (48 lanes, 79 deg, no fallback) in 23.1 s in release on PR #5898 head `1bc4fc3df6` (`main` `92b56d80b`; was 51.3 s on `2102d7be8`): over the 20 s of the issue. The issue's part gave "the loops would cross themselves" | The crossing refusal is not reproduced on this fixture (the boss positions of the issue's part are not known). The crossing is found after the plan is made. The time is that of 947 loops a level | `machining2d/adaptive_troch.rs:274-292` `check_path` |
| Two bosses, 3D Pocket adaptive | Offset rings on 4 levels on PR #5898 head `1bc4fc3df6` (`main` `92b56d80b`; was 3 levels on `2102d7be8`): "cut from the air would cut 100.0% of D at (70.43, 39.51)" | The stock ring is cut from the air. Between the bosses the fronts break into short runs. Each lead-in uses most of its run before it reaches its front, so each run stops short of the wall. The wall lap then cuts the wedge that they left at the full tool width. A probe of `plan_from_air` on this level read: 17 spiral and 66 open fronts, 75 passes, 49 retract hops (limit 8), worst load 100 percent of D at (70.43, 39.52), on the wall lap of the second boss. The runs between the bosses end at x 74.4, 73.5, 72.7 ... 64.8, each one more short of the boss wall. A fix of the wedge alone does not keep the plan: the hop law refuses it next | `adaptive/air_rings.rs` `leads` (338-396), the wall laps (209-227); `adaptive/air_chain.rs` `link`. The hop count is the open defect of #1950 |

Two trial changes were made, measured and dropped. Neither is in this
PR.

1. Material side. The theory: on an open-side 3D level the growth
   spiral travels round the stock in the air band, and that travel uses
   the geometry budget. The trial cut the centre area back to the tool
   centres that can touch material, and read the air outside the stock
   as open. The reading did not support the theory. The air band of
   this fixture is 0.01 mm wide (`OPEN_SLACK`), too thin to carry a
   revolution: the slot itself needs the 85 revolutions. With the trial
   the three levels gave: Offset rings by the hop law (9 over 8), Offset
   rings by the geometry law (604.8 k), and one adaptive level with a
   planned load of 98 percent of D. The result moved with small changes
   of the input.
2. Room and channels. The trial split an area that the one spiral does
   not plan into its wide room (the opening of the area at 0.6 of its
   widest clearance) and its channels, and planned each piece with its
   own spiral. On the 2D open slot the split plan was worse than the one
   spiral: 27.3 s in release (the one spiral: 3.7 s), 154030 moves, 9
   retract hops, and a planned load of 78 percent of D in the channel.
   The spiral that starts from a tool-size bore in a channel of 2.7 D
   cuts a slot first. The growth spiral is not the plan for a channel,
   from either end.

**What was considered and dropped.**
- Raise `GEOM_MAX`, `HOP_BUDGET` or `MOVE_BUDGET`. The slot is 1 percent
  over the geometry law and one hop over the hop law. A higher limit
  moves the limit and does not make the plan better (an earlier check on
  the issue:
  https://github.com/NeoTech/Camcraft/issues/5568#issuecomment-7432801849).
  Dropped.
- The two trial changes above. Dropped: no gain, and each changes
  toolpath geometry.
- A fix of the lead-in wedge only. Dropped for this PR: the level still
  falls back by the hop law (49 hops), so the user sees no change.
- Catalog cases (`examples/catalog`) for the two parts. Dropped for this
  PR: a catalog case pins a posted program. A program of Offset rings
  is not the result that the issue wants to pin.

**What remains for #5568.** Each row of the table is one plan defect.
The likely order of the work:
1. A plan for a slot that is open at one end: start at the open end and
   advance the front along the slot, in place of one spiral round the
   whole area. This also gives the entry from the open side. The 2D
   operation gets no stock outline with Pass start Auto
   (`crates/app/src/operation/generate.rs:1307-1313`), so the 2D open
   side needs that input first.
2. Links of the open fronts of the air plan (#1950: the hop count), then
   the lead-in in a short run between two walls.
3. A plan for an area round two or more islands (the channel law).
4. The catalog cases, when the two parts plan.

**Cost to change later.** Low. The fixtures are in
`crates/motion/tests/common/bench_5568.rs`. When a law is fixed, its
test goes green, the cut gate reports the known-fail test that passes,
and the marker is removed in that PR.
