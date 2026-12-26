## #8347 - a wire tab on steel that the kerf and the plate edge cut off holds nothing

**What was decided.** The hold law reads a tabbed wire cut's main cut
against the clamped plate, not against the main cut's own outline. The
clamped plate is the steel the WHOLE path (main cut and tab cut-off)
leaves that reaches past the convex hull of the whole path's kerf. A piece
the main cut leaves is held only if it shares material with that plate;
otherwise the main cut frees it. The finding is the one that exists, "the
tabs do not hold it", and it refuses the post as before.

**What was decided second** (the pieces past the hull; the rule is from the
review of #8968, unattended choice of tank-tbob). The law cannot see the
clamps. Where the main cut leaves other plate steel apart from the steel
that the punch hangs on, only the greater part is taken as clamped. The
punch must hang on more plate steel than all the other parts together, by
more than the area that the whole kerf takes out of the stock. At less, the
post is refused by name (`HeldByCutOffSteel`, "the main cut splits the
stock"). The width of the smaller part does not decide.

The kerf's area is the margin because the lead-in cuts into one part only:
without the margin, the side of the lead-in would decide between two equal
halves.

**What was decided third** (only the steel against the kerf counts; the
rule is from the review of #8968). Only steel that stands against the kerf
counts as plate of the cut, and a separate piece of material is not part of
the comparison: an island beside the cut holds nothing and refuses nothing.
The rule guards the steel that is counted and the piece that is judged.

The reach a piece grows to be read as standing against the kerf is ten
units of the grid of `geo2d` (its `SCALE` is 1e6). One grid unit was the
first choice and it failed: on a turned edge the rounding of the boolean
can remove the overlap, and the split then goes unseen (the BLOCKER of the
review of #8968 at head `580b9711`). A reach that is too large is on the
safe side: it can only refuse an island that stands nearer than the reach
to the kerf. The pins of #8968 record both sides: the turned split bars
are refused at every angle, and a turned separate island holds.

A second check stays from the first version of this fix (worker-6): the
punch must hang on some steel that is more than one kerf width (`2 x` the
widest pass's kerf offset) from the stock's edge and from the whole kerf. It
now decides only where the cut splits nothing, for example a thin closed
frame. It has its own finding and text (`HeldByThinSteel`).

Both checks read only a piece that carries the product: the loose short end
of a bar carries none, and must not refuse the bar job. Both run only for a
tabbed cut. `TabsDoNotHold` keeps precedence.

**What changes for a user.** A punch across a strip whose kerf leaves two
equal halves is refused now, on each side; before, each half counted as
clamped. The way out is a stock that the cut does not split, or a tab on the
greater part. This is stricter than `main`, never looser.

**Why.** Before, a piece counted as freed only when it lay inside the main
cut's own filled outline. The tab gap keeps that outline open, so a punch
whose kerf runs off the plate edge on both sides of its tab was "held" by a
sliver of steel that nothing joins to the clamped plate. Reading the whole
path's closed outline instead is not enough either: a punch with its tab at
the floor of a notch facing the plate edge keeps a plug of steel in the
notch, bounded only by kerf and plate edge. The plug lies outside the whole
outline, so "outside the outline" does not mean "joined to the plate".
Steel that the cut and the edge leave wholly inside the hull of the kerf -
the sliver, the plug - is a loose scrap. The plate is clamped away from the
cut, so the steel that reaches past the hull is what holds.

The new law never passes what the old one flagged: a piece inside the main
cut's filled outline lies inside the whole path's outline, which lies
inside the hull, and the plate lies outside the whole outline, so that
piece shares nothing with the plate. Where the kerf
splits the plate past the cut, the second decision above says which part
counts.

**Limits (not judged).**
- *The holding ligament's width.* Where the cut splits nothing, steel that
  runs on to deeper steel holds, however thin the strip at the tab is: on
  the issue's numbers (punch side at Y-10, kerf to Y-10.33), a plate edge at
  0.35 mm leaves a strip of 0.02 mm that joins the plate at its ends. The
  spark gap alone would erode it on the machine. A least strip width is a
  follow-up (the width law of #8356).
- *The greater part is taken as clamped.* If the operator clamps only the
  smaller part of a split stock, a punch on the greater part drops with it.
  The law has no clamp data to see that.
- *The thin-steel band is about two kerf widths wide.* One kerf width from
  the edge and one from the kerf add up: a closed frame of about 0.8 mm at a
  kerf of 0.4 mm is refused, and a wider one holds.
- *Clamping inside the hull.* Steel the cut leaves wholly inside the hull
  of the kerf is never plate, even if it is clamped there. Such a cut is
  refused (fails safe).
- On a punch cut, a freed piece that holds none of the product is worded as a loose scrap
  piece, not "the tabs do not hold it": the product is held, but the
  scrap drops loose. A die cut keeps the one wording: its freed slug holds
  none of the part either, so scrap cannot be told from the slug. The post is
  refused all the same (fails safe).
- The cut-off's later moves change the verdict only through the hull. A
  generated cut-off crosses the tab inside the main cut's hull, so the law
  reads the same with the main cut's kerf alone.
- *A die-opening model wider than the stock.* Its edge then lies exactly on
  the outer edge of the kerf, and on a turned part the grid rounding can
  leave a strip of about one grid unit that joins the cut-off end to the
  rest. The law reads one piece, and the split is not refused (#9035). The
  probe of the review of #8968: opening 10 x 10 mm, bar 9.4 to 9.98 mm
  wide, 45 turned angles - 316 of 1080 cuts held at head `580b9711`, 310
  with the reach of `1e-5`, and 0 with the opening clipped to the stock.
  The cause is the join of model and stock, not the touch test, and the
  probe was not repeated on `main`.
- *A model with several bodies puts every body in `part`*, also one that an
  earlier cut already freed. Such a body that stands exactly one kerf
  width from the new cut touches the kerf, carries product, and is judged
  itself: `HeldByCutOffSteel` can then refuse a good cut. It fails safe,
  and the fix is a `part` that holds one body. This line is from the
  review pre-read of #8968 (tank-tnancy); it was not run.

**Considered and dropped.** (1) Treat only the largest piece as the clamped
plate: wrong where the kerf splits the plate frame in two clamped halves.
(2) Test whether a piece touches the stock's outer edge: the sliver and the
plug touch the edge too. (3) A piece outside the whole path's filled outline
is plate (the first version of this fix): misses the notch plug.
For the split plate: (4) A width limit alone (the first version of this
fix): a cut-off end wider than about two kerf widths still read as clamped,
and the program posted. (5) The check on every held piece: a bar's loose
short end carries no product, and refusing it would break the bar job.
(6) A fixed ratio between the parts: an invented constant. (7) Both halves
of an even split count as clamped (the rule of #8356): nothing in the
project says so, and a wrong guess drops the punch on the machine.

**Cost to change later.** `weak` holds both checks, `stands_at_kerf` the
kerf-touch rule and `plate_at` the plate rule
(`crates/sim/src/verify/wire/slug.rs`); `cut_stock` and `PriorCut`
(#8360) live in the same file; the findings are in `finding.rs`. The pins
are `hold_split_tests.rs` (each split case, the thin frame, the
separate-island rows and the two holds that must stay), the sliver, plug
and scrap pins in
`hold_tests.rs`, and in `crates/app/tests/wire_tabs.rs`
`a_tab_whose_kerf_runs_off_the_plate_edge_refuses_the_post`,
`a_tab_on_a_plug_left_in_a_notch_refuses_the_post` and
`a_tab_on_the_smaller_end_of_a_split_bar_refuses_the_post`.
