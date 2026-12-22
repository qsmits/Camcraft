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

## #538 - Wire EDM: a die cut posts its skims with its tabs (flow slice 53b)

**What was decided.** The app, the verify, the simulation and the post
take tabs together with skims on a **die** only:

- Door (`wire_op::skims_refusal`): the tabs arm is dropped for a die.
  It stands for a punch ("a tabbed punch cannot be skimmed yet: each
  skim stretch would return over its finished surface with the wire
  cutting; back-and-forth passes from tab edge to tab edge are not
  built") and for a left, right or centre cut ("tabs on a left cut").
  The 4-axis, burnout and taper arms are unchanged; every arm is now
  pinned by a test.
- Verify (`wire_verify::cutoff_from`) reads the passes with
  `plan_split` (Q7); a count that does not split - a skim added or
  removed after generation - reads "regenerate", never a guess.
- Simulation (`sim verify/wire/passes_tabbed.rs`): the passes come in
  as move ranges; the main cut and the cut-off are judged at the rough
  kerf, each skim at its own. The hold law reads everything before the
  cut-off: on a die that is the main cut alone, so the main cut must
  free nothing and the cut-off frees the slug with no capture stated.
  A punch with skims, a skim count the path does not hold, and ranges
  out of the die's order (main, cut-off, skims) read unreadable by name.
- Post (`posting_wire_passes.rs`): main cut, program stop (secure the
  slug), tab cut-off, program stop (take the slug out: Q5), then one
  section of the skims, each skim's condition before its first move.
  The skims section opens on a skim, not on a rough pass: `PARAM
  WireSkimSection` (the count of skims before it) tells the post so, and
  the Generic ISO and Sodick Mark 21 posts number that first pass
  "SKIM 1" and give it a skim's flushing and condition, exactly as a
  skim announced mid-section in an untabbed cut. The Sodick LN2W, G-EDM
  and Brother wire posts refuse that section by name (they would post
  skim 1 as a rough pass). The post refuses a tabbed punch with skims
  by name too.
- The Agie native job keeps refusing tabs and skims (the control runs
  the trims itself); a unit test pins it.

**Why die only (stricter reading, caller's order).** In the 53a plan a
tabbed punch skim walks each stretch and returns along its own kerf as
a cutting move (feed, the skim's condition, power on), so it sparks
again over the surface it has just finished. That touches size and
finish, and nobody has decided that it is harmless. A die's skims are
full untabbed laps after the slug is out and have no such return.

**Known limits (follow-up slice 53c).** A tabbed punch with skims, and
a reversed skim on a tabbed punch ("a tabbed punch cuts every skim in
the main cut's direction and returns along its kerf; back-and-forth
passes from tab edge to tab edge are not built yet"), wait for
back-and-forth passes from tab edge to tab edge. The 53a punch plan
stays in motion, unreachable. The tabs' own return along the kerf
(main cut and cut-off) is a cutting move too; the module comment of
`tabs.rs` now says so (no change of behaviour).

**Considered and dropped.** Opening the skims section on its first
skim's condition as a rough pass (the first build: skim 2 was labelled
"SKIM 1" and Sodick cut skim 1 on the rough flushing); one section per skim (each would rethread
and cut the wire between skims); posting the punch order behind a flag.

**Safety.** Dropped refusals: tabs with skims on a die, at the door, at
generation, in the simulation verify and in the generic and Sodick
posts. Standing: a tabbed punch with skims (door, generation, verify,
post), tabs with skims on left / right / centre, with a taper, a 4-axis
cut, a burnout, a closing overlap, the control's compensation, a
reversed tabbed pass, and the Agie native job.

**Cost to change later.** Small: the post's tabbed sections and the
sim's pass ranges are one module each.
