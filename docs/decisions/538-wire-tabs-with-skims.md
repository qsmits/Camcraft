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
the post and the simulation verify still refuse a tabbed punch with skims (slice 53b). Refusals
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

## #538 - Wire EDM: a punch held by one tab posts its passes back and forth (flow slice 53c-2)

**What was decided.** The app, the simulation and the post take the
53c-1 plan of a punch held by one tab with skims:

- Door (`wire_op::skims_refusal`): the punch arm of 53b is replaced by
  R1 - a punch held by two or more tabs with skims is refused by name;
  one tab passes. The 4-axis, burnout, taper and open-run arms stand.
- Simulation (`passes_tabbed`, `slug`): the passes tile in the punch's
  order (main cut, each skim with its connector from the pass before,
  the tab cut last), each judged at its own kerf; a mark count the cut
  does not state reads "regenerate" (R8). The hold law runs at the end
  of every pass before the tab cut, not only before it: material once
  freed stays freed, so the result is the same, but the first pass that
  frees the punch is named (`TabsDoNotHold { pass }`).
- Post (`posting_wire_shuttle.rs`): one section, the wire threaded
  once; the k-th cutting move of the section must be the k-th move of
  the path, or the post refuses (R7); each skim's `EdmCondition` right
  before its first move; before the tab cut `PARAM WirePass "tab cut"`
  and the tab cut's condition. The engine refuses `WirePass` to a
  script that does not declare `wireTabCut` (R6: the Sodick LN2W,
  G-EDM and Brother posts). The Agie native job keeps refusing tabs and
  skims. The PARAM doors moved out of `engine.rs` first (prep commit).

**The stop before the tab cut (Q-a as the coordinator reversed it).**
The stop must keep the wire in with the power off. What the sources
give (repo, and the coordinator's research note of 23 Dec on the LN
manual and the Agie emulator):

- Generic wire ISO: M00 is taken from RS-274 / ISO 6983 as a
  program-control word (decision #533 in RECOMMENDED.md), a stop of
  program, spindle, coolant and feed; nothing says what it does to the
  wire or the generator, and controls differ. The post cuts the wire
  only with `edm.codes.cut` or the operator after a "CUT THE WIRE" line.
- Sodick: the LN1W / LN2W training manual (part 6300015, 2012) lists
  M00 as the program stop and T90 / T91 as cut and thread, and its
  examples stop with M00 alone just before the contour closes and cut
  on with no T90 or T91 - the wire stays in. It does not say in words
  that the power is off.
- Agie (native job): one tab is the job's own separation cut; the stop
  before it is the job's event "drop-out part to be held" (AESF) with
  the action Stop, type 1 "execute separation cut" - never M00 / M01. On
  the emulator an ISO with M00 or M01 before the tab imports, but the
  control draws no path. Slice 53c does not build that route: the Agie
  job keeps refusing tabs and skims by name (agie_profile.rs).

So until the owner has tested the stop on his machine, all three
refuse a punch held by one tab with skims, by name and in shop words:
"the stop before the tab cut must keep the wire in with the power off;
this is not yet proven for this control - test it on the machine
first". The generic ISO and the Sodick posts declare `wireTabCut` (they
read the mark and never print the tab cut as a skim) and write the stop
behind one switch each (`TAB_STOP_KEEPS_WIRE = false`): with it true -
in a test copy only - they write "(SECURE THE PUNCH)", "(CHECK THAT THE
POWER IS OFF)", M00 alone on its line (no T90 / T91, no wire cut), then
"TAB CUT ...", the tab cut's condition (Sodick: the rough's flushing
word first, Q-d) and the one tab cut move; the program ends in the
kerf, where the section's end cuts the wire. The owner's answer is the
one line that sets the switch, with his test cited at it.

**Why.** Prime Directive: a punch that falls while the generator is on
can short the wire or be cut by it; a stop whose effect on the power is
guessed is a silent wrong answer, so it is refused, never posted.

**Considered and dropped.** Writing M00 on the posts' own use of it or
on the Sodick examples alone (the power state is not stated); M01 (it
can be switched off at the control); M00 / M01 on the Agie (the control
draws no path); a machine-file code for a stop that keeps
the wire (a new `edm.codes` key the order did not ask for - a good
follow-up: the generic post takes every EDM word from the machine);
leaving the stop out (the order forbids it); goldens of the refused
programs (a golden is a program the gate passes) - the tests pin the
refusal and, behind the test switch, the order of the stop.

**Safety.** Dropped refusals: a punch held by one tab with skims at the
door, in the simulation verify and in the app's post stream. Standing:
two or more tabs (R1), a reversed skim (R2), the tab law (R3), a lead
that crosses the punch (R4), the other wire posts (R6), a program whose
moves do not match the path (R7), marks the cut does not state (R8),
the stop before the tab cut on both posts that read it, the control's
and wear compensation with tabs, tabs with skims on an open run, a
taper, a 4-axis cut, a burnout, and the Agie native job.

**Cost to change later.** Small: a proven stop is one switch and its
citation per script; another post takes the tab cut by declaring
`wireTabCut` and reading the mark, with its own golden.

**Known limits.**

- The hold law of the plan (`shuttle_hold`) treats the plate as unbounded: it asks only whether the waste beyond the tab stays
  outside the burned region, and ignores the stated stock outline. A tab
  near the plate's edge can be judged as held to the plate when the stock
  outline is narrower than the waste the law assumes: the piece beyond the
  tab may in fact be a loose sliver between the kerf and the plate's edge.
  Until the law reads the stock outline, place the tab where the plate
  reaches well past the profile. The same gap is in the simulation's hold
  scan (filed as #8347; its fix is a commit of its own).
- A tabbed punch WITHOUT skims on `main` has the same gap the independent
  read named B1 (a tab in a pocket whose mouth the main cut burns away
  holds the punch to a piece that is itself cut loose): the hold law of
  53c-1 runs on the back-and-forth plan only. It is filed as its own issue,
  not fixed in this slice.

## #538 - Wire EDM: the punch cut back and forth, after the delta read (flow slice 53c-1 delta, D1)

**What was decided.**

- **D1, the main cut's run out is a way of its own.** When the start hole
  is not beside the tab, the main cut runs from the lead's foot out to the
  tab's nearer edge and back along its kerf before it goes round. The run
  out cuts that stretch of profile, the other way round. It is now stated:
  `PlanSplit::run_out` and, in the pass note, "the main cut's run out
  <turn> over moves 1 to n" before the main cut's way. The main cut's way
  starts where the run out ends (back along its kerf, then on round to the
  far edge). `plan_split` reads `None` (regenerate) unless the main cut
  states every move from the lead's foot on: its run out from move 1, the
  other way round, then its way; or its way from move 1. A note of the
  earlier form whose main cut skips its run out reads `None`.
- **D2 (the plate's edge in the hold scan)** is not in this entry: it hits
  `main` as well and is fixed as #8347, in the hold scan that `main` and
  this slice share.

**Why.** The delta read of 53c-1: a post that switched the offset on over
the ways alone would have cut the run out without it.

**Considered and dropped.** For D1, the run out as one more entry of
`ways` (the ways would no longer be one per pass); a post refusal of the
control's offset whenever there is a run out (the control's and the wear
offset are refused with tabs anyway; the plan should still say what it
cuts).

**Safety.** No refusal loosened. Added: a main cut whose stated moves do
not start at the lead's foot reads regenerate. Both posts
keep refusing the punch on one tab with skims. The thinnest link the hold
law accepts (0.04 mm in the read's random set) stays an owner question.

**Cost to change later.** Small: one field and one note clause.
