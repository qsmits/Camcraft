## #538 - Wire EDM: skims planned round the tabs of a die or a punch (flow slice 53a)

Provisional owner answers of the stage 8 wire plan, built with the
recommendation; listed for the owner to confirm.

**What was decided.** A tabbed wire cut with skims is planned in cut order
by the side that stays in the machine (Q10: a word, not a field):

- Die (the outside stays): main cut, tabbed; the tab cut-off; then each
  skim as a full, untabbed lap. A die skim may be reversed. Q5: the slug
  is taken out after the tab cut-off and before the skims, always - the
  path says so; the stop itself is the post's (slice 53b).
- Punch (the inside stays): main cut, tabbed; each skim walked round the
  same tabs, every gap a half-width of tab width / 2 plus that skim's own
  kerf offset, so each skim leaves the bridge the main cut left; the tab
  cut-off last. Q6: the tab cut-off stays on the main cut's line (today's
  offset law, cut-off condition offset = main offset within 1 um), so each
  tab keeps a witness of the rough offset less the finishing offset, said
  in numbers. A reversed skim on a tabbed punch is refused by name.
- Left, right, centre (open runs): tabs with skims stay refused by name.

Q7: the passes are read back from the path by the return-count law, with
no schema change: die T + T + S returns, punch T + S x T + T
(`plan_split`); any other count reads `None` (regenerate). `cutoff_split`
is its reading with no skim and reads exactly as before.

**Why.** The tabs must hold whatever stays until its last pass is cut: a
die's slug is waste, so it can go before the skims and the skims run as
clean laps; a punch is the product, so it must stay held through every
skim. Reading passes by returns needs no new file field and keeps every
saved project as it is.

**Considered and dropped.** Tab cut-off on the finishing offset for a punch
(no witness, but the cut-off would need a condition of its own per offset
and a new offset law); reversed tabbed punch skims (the tab walk would need
its own reverse law); explicit pass marks in the path (Q7: later).

**Safety.** Slice 53a is motion only and unreachable: the operation door
(`skims_refusal`), the post and the simulation verify still refuse skims
with tabs until slice 53b. No output of a job that posts today changes.

**Cost to change later.** Small: the plan is one module (`plan.rs`);
explicit pass marks would replace the return-count reading without
changing the cut order.

## #538 - Wire EDM: a punch held by one tab cuts its passes back and forth (flow slice 53c-1)

Owner decision of 22 Dec (the sketch "punch back and forth"): the start hole
beside the tab; the rough once round from one edge of the tab to the other;
skim 1 the other way; skim 2 forward again; the wire is not cut between
passes; the tab is cut last. Slice 53c-1 is the motion plan only. It replaces
53a's punch plan (every skim round the same tabs from the threading point),
which a finished skim would have sparked a second time on the way back.

**What was decided.** A punch with skims and tabs is cut by
`shuttle::punch_shuttle`: a lead to the nearest point of the stretch between
the tab's two edges on the rough ring; the rough round to the far edge (if
the lead lands mid-stretch, first to the nearer edge and back along its own
kerf); each skim from the edge the pass before ended at, down a 45 degree
connector to its own offset (the connector cut under the smaller offset) and
round the other way; the last pass's connector climbs to the rough line under
its own offset; the tab cut crosses the gap on the rough line as one move,
last. The program ends in the kerf at the tab. Laws: the kerf law per pass at
its own offset, and a new tab law (`laws::tab_clear`): no move before the tab
cut brings its kerf onto the tab's bridge.

Provisional answers (coordinator, 23 Dec), listed for the owner to confirm:

- **Q-a (reversed by the coordinator, put to the owner):** a stop before the
  tab cut, always, with the wire kept in (power off; the wire neither cut nor
  threaded again), and a line in the program that says to secure the punch.
  A stop that cuts the wire is a property of today's post words, not a law.
  Slice 53c-2 must prove, from our own public sources and post definitions,
  for the generic ISO post and for Sodick, that a plain program stop at that
  point keeps the wire and switches the power off; a post where this cannot
  be proven refuses the cut by name, and the stop is never left out. The
  main-cut stop with cut and re-thread stays as it is. 53c-1 leaves room for
  it: the path marks where the tab cut begins (the last pass mark).
- **Q-b:** a start hole not beside the tab is allowed; the rough retraces the
  shorter side on its own line (powered, in its own kerf) before it goes
  round. A tie goes to the tab's high edge first, always.
- **Q-c:** the program ends in the kerf at the tab; the post's section end
  cuts the wire there; no return to the start hole.
- **Q-d:** Sodick flushing for the tab cut is the rough's (53c-2).
- **Q-e:** two or more tabs with skims on a punch are refused by name (R1); a
  serpentine plan for more tabs is a later slice (53d).
- **Q-f:** the pass marks ride a fixed-prefix note (`PASS_NOTE`) in the
  existing notes, no schema change; `plan_split` reads a punch with skims
  from it and reads `None` (regenerate) on any mark out of form.
- **Q-g:** only the generic wire ISO and the Sodick posts will declare the tab
  cut (53c-2); every other post refuses it by name until its own slice.

**Why.** The punch is the product: no pass may cross a finished surface, and
the tab must hold the punch until every pass has cut its profile. Back and
forth from one tab gives both with one threading. With a second tab, reaching
the next stretch needs a cutting return over a finished surface, crossing a
holding tab or a rethread in the kerf; none is provable, so it is refused.

**Considered and dropped.** 53a's punch plan (each skim round the same tabs,
returning to the threading point: retraces finished skims); a normal-then-
tangent connector pair (its tangent piece would be retraced); the up
connector under the rough's offset (it would reach into the finished punch);
an additive `pass_starts` key in the path (needs a schema change and the
split of two files over 400 lines first).

**Safety.** Unreachable for the user: the operation door (`skims_refusal`),
the post and the simulation verify still refuse skims with tabs. Refusals
added: R1 (more than one tab), R2 (a reversed skim), R3 (the tab law: lead,
main cut, skim or connector), R4 (a lead that would cross the punch). Kept:
the tab cut-off offset law, a tab that does not fit at a skim's offset (names
the skim), a closing overlap with tabs, tabs on an open run, and every die
refusal of 53a. Tabbed cuts without skims and every die plan are unchanged.

**Cost to change later.** Small: the plan is one module (`shuttle.rs`); a
schema key for the marks would replace only `marks` and `split`.

## #538 - Wire EDM: the punch cut back and forth, after its independent read (flow slice 53c-1 review)

**What was decided.**

- **A hold law** (`shuttle_hold`): the waste beyond the tab must stay joined
  to the plate after the main cut. The burned region is the rough wire ring
  grown by its offset plus one arc tolerance (5 um), with the lead's strip
  (run on by the offset past each end); the waste just beyond the tab's
  bridge must lie outside every loop of it - neither in a hole of that
  region (a loose piece) nor in the band itself (burned to a hair).
  A tab in a pocket whose mouth is under four offsets (two kerf widths) holds
  the punch to a piece the main cut frees: refused by name, telling the user
  to move the tab to where the profile is wider. The arc tolerance makes the
  law strict by 5 um per side: a mouth within about 10 um of four offsets is
  refused, a wider one cuts.
- **The ways in the pass note** (`shuttle_marks`): after the marks, `; one
  way: ` and each pass's profile moves and turn ("the main cut clockwise over
  moves 1 to 57, skim 1 counter-clockwise over moves 59 to 63, ..."), read
  into `PlanSplit::ways`. The lead, the main cut's run to the near edge and
  back, the connectors and the climb into the tab cut are not in a way. A
  note without the ways still reads its marks, but `plan_split` reads `None`
  for it (regenerate). The control's and the wear offset with tabs stay
  refused until a post reads the ways.
- **The tab's mark in shop words:** "a small mark stays at the tab, about
  <tab width + 2 x the last pass's offset> mm wide; its height depends on
  the last pass". The height was dropped: whether the condition table's gap
  includes stock for the skims is not known, so no height is certain.
- **Each refusal says what helps:** the tab law asks for the start hole only
  for the lead; for any other move it asks to move the tab. A kerf-law
  failure of a planned pass asks to move the start hole or the tab.

**Why.** The independent read found a tab that holds nothing (B1), laws
whose removal no test saw (S2, S3), marks a control-offset post would have to
guess from (S4), a witness height the module's own gap definition
contradicts (S1), and advice that could not help (S5).

**Considered and dropped.** Leaving the hold to the simulation's scan of
slice 53c-2 alone (the path would still promise a hold it does not have);
a raster flood fill of the waste (its cell size would decide the answer); the
ways in a schema key (needs the split of two files over 400 lines first).

**Safety.** Still unreachable for the user (the operation door, the post and
the simulation refuse skims with tabs). Refusals added: the hold law. No
refusal loosened; every 53c-1 refusal kept, and pinned.

**Cost to change later.** Small: the hold law is one module; a schema key
for the marks and ways would replace only `shuttle_marks`.
