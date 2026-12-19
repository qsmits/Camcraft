## #3756 - Bore rides the shared circle ring set; its ring restarts link at depth (2026-12-18)

- **Chosen:** `bore`'s Rings strategy takes its rings from the shared
  circle ring code (#3755): `ring_loop` polygons sized by the operation's
  own `tolerance` sagitta budget, cut as the polygon's exact half-turn
  arcs (`ring_walk`, G3 climb / G2), and linked ring-to-ring at depth by
  the ring law (`RingLinks` with a `CircularDisk`: center, `rc`, climb,
  `stepover = rc / count`, `rings = count`, `inside_out = pass_start !=
  Outside`). The certification disk is the shared 512-tessellation
  `circular::disk`. The per-hole `Motion` is built inside the hole loop,
  so no hole reads another's top of cut and each hole carries its own
  ring links. The #3360 entry sweep (dive at the hole centre, radial
  sweep opening the innermost ring) stays as pass 0; ring phases
  alternate on the ring index. The Helix descent guard in
  `descent_helix::plan_helix` keeps the circular tangent law off a pass
  start at the disc centre, where it has no tangent by definition, and
  lets the general room law place the orbit.
- **Why:** the issue's contract: Bore has no own ring code, rings are
  exact arcs by the chord tolerance (not a fixed 256 chords), and the
  ring-to-ring link is a stepover link at depth - a lift only with a
  named reason. The old ring restart lifted to hop and plunged back down
  the column just cut (#1665's named lift), the P1 defect. The sweep is
  not ring code and not a ring-to-ring link: it is the #3360/#1556 entry
  cut, and the floor-coverage law needs it - with rings only, a
  one-ring hole dives at a floor-room point off the wall (M8.1's dive
  rule) and leaves the inner floor disc uncut (bore_core_tests'
  `worst_uncut_within` measured a 0.83 mm gap on the (10, 20) fixture).
- **Considered and dropped:** dropping the sweep and covering the inner
  floor another way - dropped because the coverage argument (#1556: the
  dive's disc and the ring's band meet or overlap whatever the ratio)
  is proved with the sweep, and re-proving it without one had no route.
  Letting the circular tangent helix law run at the centre - dropped: it
  answers `rho > 1e-12` and falls back to a ramp along the sweep, losing
  the helix the baseline posts (28 arcs became 0 in the full-turn pin).
  `CircularDisk.rings = passes.len()` - dropped: the sweep is not a
  ring, and `plan_helix` reads `rings` as the ring count.
- **Test-shape updates, each with its baseline evidence:**
  `full_turn_halves`' bore count 49 -> 42 (the 256-gon fitted to three
  arcs per ring; the shared set writes two exact half turns - the helix
  entry's 28 arcs are unchanged); `bore_ramp_angle`'s ring-restart test
  rewritten - the axial dive and the "column" note it pinned are exactly
  what this issue removes, and the #1665 naming law stays pinned by the
  first test (ramp angle never exceeded). The catalog golden
  `2d/hole-work` regenerated: every level loses its lift-and-replunge
  block and its three fitted arcs become two exact half turns; the dives,
  sweeps and level links are byte-identical.
- **Old-planner records updated at the quick gate's first run** (both are
  pins of the OLD planner's readings; the pin helpers print the table as
  read, ready to re-pin): the `kernel_laws` bore readings table
  (`lifts 1->0, re 1->0, col 1->0`; the unnamed link lift that broke the
  link law is gone, "link L6" -> "L6" - the standing L6 is the law's own
  reading of a full-width cut outside a named slot, which Bore reads on
  every kind); and the nine `kernel_bore_*.cl` goldens regenerated with
  the sanctioned `WRITE_GOLDEN=1` route (auto 62 -> 26 moves, through 93
  -> 39; the per-ring rapid-up/plunge-down blocks are gone, the rings are
  the exact half turns, the links are tangent arcs at depth; no other kind
  moved, no note changed - the baseline lift was unnamed).
- **App-side records re-pinned at the quick gate's rerun** (both pinned
  the OLD planner's shape; found by the rerun's two red app suites):
  `hole_order_bore.cl` regenerated with the sanctioned `WRITE_GOLDEN=1`
  route (328 -> 128 moves; the per-ring rapid-up/plunge-down blocks are
  gone; the hole order the test exists for - start pick first, end pick
  last - is unchanged, and its own `cut_order` assertion passed before
  and after); and `bore_entry.rs`'s NC shape assertion re-pinned from
  `plunges > 0` ("the ring re-entries are plunges into cut columns") to
  `plunges == 0`: the rings now link at depth and every descent of a
  non-centre-cutting cutter is the named ramp substitution, so no Plunge
  move stands. The safety properties are untouched: the audit's
  `first_solid_plunge == None` stays, the named substitution stays (it is
  now the witness that the law fired), and the centre-cutting test in the
  same file still convicts a real axial dive, so the audit is not blind.
- **Cost to change later:** removing the sweep re-opens the one-ring
  floor gap (`bore_core_tests` refuses it); removing the centre guard
  turns a helix-entry bore's helix into a ramp (`full_turn_halves`
  counts the arcs); changing `rings` mis-sizes the helix room law
  (`plan_helix`'s concentric fallback).

## #7576 (review of #3756's PR) - the ring law for a stay-down link, in one rule (2026-12-18)

- **Chosen:** the review's BLOCKER class - "a keep-down link that the
  ring law does not prove" - is closed with one rule at one site: the
  KeepDown level-link arm of `ladder_links::level_link` proves the feed
  a second time by an analytic ring law (`feed_meets_a_ring`): the chord
  `a -> s` is tested against each ring circle of the plan's own
  `CircularDisk` (`radius - stepover * j`, the exact circles the cut
  rides, #1558 - never the polygon the links are placed on), banded at
  `RING_PROOF_TOL = 1e-9`, with each end's own ring exempt, at each turn
  of the work frame. A chord that meets a ring circle away from its own
  ends is refused by name (`RING_CROSSING`) and takes the existing
  named-lift path to `hop_z` (#6797 precedent). The gate is
  `ring_links.circular.is_some()`, so the rule covers Bore and flat
  Circular and nothing else; pockets and every other kind keep their
  present proofs. The review's red was a representation mismatch: the
  verifier checks the emitted arcs while the proof checked stored
  polygon chords with a strict sign test that read a contact landing
  exactly on a vertex as no crossing; a turned frame turns each
  degeneracy into a proper crossing.
- **Why:** the rule the review asked for ("each feed link at depth of a
  ring Bore, the return to the centre between levels included, crosses
  no ring of its level, at each turn of the work frame"), proved on the
  exact circles rather than the polygons, so the verdict cannot depend
  on the frame's rounding. The analytic test is orientation-invariant by
  construction.
- **Considered and dropped:** re-routing the level return to stay in
  one band (a ring-hugging arc) - dropped: the review asked to close the
  class with the crossing rule, the lift path is the reviewed precedent
  (#6797), and a new arc law for level returns is a design of its own.
  Widening the verifier's touch tolerance - dropped: the review's own
  words, and it hides the class instead of closing it. Checking the
  emitted arcs instead of the plan's circles - dropped: the link is
  proved before it is emitted; the circles are the arcs' own definition
  (#1558).
- **Two stability bands found while pinning:** a chord whose ends both
  stand on one circle has its second root at t = 1, and rounding moves
  it across a strict window edge - the verdict would flip with the
  frame; the root windows and the dip test are therefore banded (a
  tangent at the band reads as a contact; a root within
  `RING_PROOF_TOL` of an end reads as the link's own departure or
  arrival). Pinned by `ladder_links_tests`' three ring-law tests.
- **Pins:** `ladder_links_tests` (the law itself: refuse the review's
  return-to-centre shape and a wall-ring home, pass a short chord of one
  ring and the innermost ring's return, refuse an interior tangent, a
  diameter and a dip); `bore_rings.rs` (a two-level KeepDown bore at an
  even and an odd ring count, climb and conventional: the lift is named
  and no feed at depth crosses a ring; a Bore with a helix radius twice
  the wall radius keeps every feed point inside the wall - the
  review's SHOULD-FIX); `quarter_turn.rs` (the app-level pin at an even
  and an odd ring count in climb and conventional: unturned clean, 30
  degrees equal).
- **Behaviour change, named:** a KeepDown level return of a ring plan
  that would cross a ring now lifts instead of feeding. Inside-out
  orders keep the provable case (the innermost ring's return to the
  centre stays inside its disc and feeds); a return from the wall ring
  or an inner ring across the rings between lifts, by name.
- **One golden moved, regenerated at the sanctioned route:**
  `kernel_circular_ramp.cl` (+6/-3, moves 30 -> 32). The flat
  Circular's Ramp entry promotes `links.level` to KeepDown itself
  (#1807, circular.rs: "reuse the proved keep-down link"); that link
  was a radial feed from the innermost ring's home out to the next
  ring's start - crossing the rings between, invisible to the strict
  polygon proof, the review's class exactly. The law refuses it, the
  tool lifts to the retract plane and re-enters, and the note names
  the ring law. The other eight `kernel_circular_*` baselines and the
  nine `kernel_bore_*` baselines are unchanged (Plunge entries keep
  Clearance; neither kind promotes elsewhere).
- **Five flat-Circular pins re-pinned to the named lift (2026-12-18).**
  The same class reaches the flat Circular through the #1807
  promotion: its level return runs from the innermost ring's home back
  over the centre to the next level's outer ring home, crossing the
  rings between - on an axis-aligned fixture, at points the strict
  polygon proof read as vertex contacts. Five pins encoded the old
  feed; each keeps its safety property and gains the named lift:
  `circular_ring_grid` (three tests: no requested ramp becomes a
  plunge, the ring-law lift is named, no other lift appears, and the
  on-grid/off-grid paths stay equal - #5572's own pin);
  `circular_rings_link_at_depth` (#3755: the within-level walk still
  links at depth and verifies clean; the Ramp entry's nine level
  returns lift by name, Plunge and Helix keep no lift);
  `every_ring_level_of_the_ramp_entry_is_entered_by_the_ramp` (#1609:
  unless the ring law lifts the level link, no level is entered by an
  axial move; after a named lift, the re-descent substitutes by #1609's
  law - axial, at the plunge feed, named). Red-before: with the law's
  hook removed, all five law-dependent assertions fail on their own
  text; restored, the binary is green (123/123).
- **App fixture re-pinned at the quick gate's rerun (2026-12-18).**
  The rerun (`quick-20261218-103313`, 715 steps) left one red step,
  `files_c`: `circular_stay_down.rs` held the last two records of the
  pre-rule stay-down shape. At stepover 0.5 the fixture's rings are
  {1.0, 0.5} (rc = 1.0, EM-0400-2FL), and the Ramp entry's return to
  the next ring is radial from the innermost ring's home to the next
  level's home: its chord crosses the inner ring circle between its
  ends, so the law refuses every level link. At stepover 1.0 the one
  ring's return stands on its own ring circle (the band reads a root at
  an end as the link's own arrival) and stays down. The re-pin: the
  lifts assertion becomes per-geometry - stepover 1.0 -> one lift,
  stepover 0.5 -> five lifts (four named lifts plus the final level's
  retraction), in both turns of the climb; the golden
  `circular_ramp_stay_down.cl` regenerated at the sanctioned
  `WRITE_GOLDEN=1` route (68 -> 80 moves; the four stay-down level
  feeds become the named lifts and their axial re-descents at the
  plunge feed, #1609's substitution; the golden holds no Feed line
  after the re-pin). The safety property is the simulation, not the
  shape: `gouge_cells == 0` holds on all four climb x stepover
  combinations with the law active (each combination runs the
  simulation inside the loop).
