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
