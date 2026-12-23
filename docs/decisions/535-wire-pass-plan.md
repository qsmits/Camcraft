## #535 - The wire passes as one plan table (flow slice 52b)

**What was decided.**
1. The Passes group of a Wire Contour is one kit table Cut · Condition ·
   Offset · "…", in cut order: "Main cut", "Stop · cut off tab" (only
   with tabs; its condition is the tabs' cut-off condition, so that row
   left the Tabs group), then "Skim n" ("· reverse" when reversed).
2. The Offset cell is wire radius + gap: the radius of the mounted wire
   (the command door admits a condition only when its own wire matches
   it), else of the condition's own wire; "not stated" without a gap.
3. A skim's "…" menu: Reverse, Move up, Move down, Remove (the ends are
   off with the reason in the hover). The main cut and the stop have no
   menu.
4. "Add skim" at the group foot proposes a condition (provisional owner
   answer Q8): of the machine's skim and finish conditions for the
   mounted wire, the one with the largest offset that is not larger than
   the last pass's, the first in the file's order on a tie, never the
   last pass's own; empty when none fits. It is off at 16 skims, with
   tabs (the door refuses skims with tabs in this base: "skims and tabs
   are not cut together yet"), and on an Agie post ("the control runs the
   trims from its technology"), with the reason in its hover and, on an
   Agie post, as a note under the result line.
5. The result line: "= 4 cuts · last offset = wire radius 0.125 + gap
   0.010". The folded summary: "4 cuts · last offset 0.135".

**Why.** Frame 24 and the plan of slice 52. The table shows what the door
admits: until the tab cut and the skims are planned together (slice 53),
the page adds no skim while tabs are on.

**Considered and dropped.** Proposing the same condition again on an
equal offset (a repeat pass): Q8 says "the next" condition. The radius
from the condition's own wire first (as the Setup home's table does):
the cut is made with the mounted wire, and the door makes them equal.

**Cost to change later.** Low: `wire_page_plan.rs` holds the rows, the
proposal and the edits as pure functions.
