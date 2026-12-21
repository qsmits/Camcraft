## #7471 - A radial stepdown on Rotary Guided, skipping air (slice 1: the kernel)

**Decided.** `motion::multiaxis::rotary_guided_ladder` cuts Rotary Guided
in radial levels of one stepdown, from the setup stock's outer radius
about the axis down to the operation's stock to leave, on the shared
ladder of #7470 (`rotary_ladder`: `Ladder`, `allowances`,
`level_floors`, `Air::hold / spans`), not a fork of it. This PR is slice
1 of two: the kernel, the ladder and their pins. Slice 2 adds the
Passes-tab fields, the project file, MCP (`add_operation` /
`edit_operation`) and the generate-arm branch. Until then no user path
reaches the ladder: the arm still calls `rotary_guided_leave`, and Rotary
Guided with no stepdown is the kind as it was.

- **The level law is #7470's, unchanged.** Level `k` of `n` is the kind's
  own finishing plan at the stock to leave `s` (#7409's grown ball), every
  ball centre held outside the floor `F_k = R - (k + 1) * stepdown`; the
  last level holds nothing. So at every station the ball's lowest point
  on level `k` stands at most one stepdown inside the level above, in a
  groove the upper levels could not enter as on the open diameter. `R`
  is the stock's farthest vertex about the axis (Rotary Offset's reading,
  M13.8); `n = max(1, ceil((R - rho_low - s) / stepdown))`, `rho_low` the
  lowest part radius under the finishing plan. Max passes caps `n` and a
  ladder that needs more is refused by name, never squeezed.
- **Where the hold enters Guided.** The kernel walks, orients and clips
  each pass as before. On a stepdown level each kept stretch is then held
  outside the floor and cut into its spans that meet stock
  (`rotary_guided_ladder::held_spans`, one call in `link_passes`). Each
  span is emitted as a stretch is today: the first opens the program, the
  others take the kernel's own Lift hop (retract along the radial, index
  on the hop cylinder, plunge along the next radial). With no stepdown
  the call is not made and the stretches are emitted as they were.
- **The plan's reach in the notes** (`largest ball-centre radius R`) is
  read before the hold, so every level states the same summary and the
  ladder says it once. With no stepdown the stretches are the same, so
  the value is the same.
- **Air.** The shared two tests of #7470: outside the bar's enclosing
  cylinder (the chord's exact nearest approach, less the ball and the
  pose drift), and a retrace of the level above. Guided poses the tool on
  the radial only (lead and lag are refused by the kind), so the retrace
  test is always on. The stock is the setup's blank: the in-process stock
  of the setup's earlier operations (the issue's Expected 3, last
  sentence) is not read here; #7511 and #7574 track it for every rotary
  kind.
- **The links.** The hop and clearance cylinders are raised to
  `max(R + r, rho_mesh + r + s)` plus two chord budgets (ball centre), so
  no rapid meets the bar; the note names the raised cylinder. Levels join
  by a rapid index on that cylinder, as Rotary Flow's do.
- **Each level is proved** inside the kernel as the finishing pass is:
  the walk's guards on the plan, and the swept-ball proof of every
  emitted move with the grown ball against the part (`prove_path`). The
  joined program is proved again with the real ball against the bare
  part. With no lateral shift a held centre stands further out on the
  very line the radial drop swept the ball down to reach that station, so
  the ball there is as clear of the part as the drop proved; under a
  shift that line turns slightly, and the swept-ball proofs read it. No
  guard is loosened: a level
  that fails a guard is refused by its words, with the allowance named.
- **Verify reads each level against the stock the levels before it
  left.** The radial field law (`sim::verify::rotary_hits`) carves the
  bar move by move. Pinned on the test oval: with 2.5 mm of flute over
  4.5 mm of bar, one full-depth pass strikes the shank on 212
  moves (pinned: more than 50, on plain `main` too), the 1 mm levels on
  none.
- **Refused by name with a stepdown:** no stock, an empty stock, a stock
  with no finite radius, a stepdown or cap out of range (the shared
  checks), a cap below the levels needed, a stock the passes never
  reach, the spiral end links (they stay in the cut from pass to pass, so
  a level cannot split its passes into spans; one way and both ways
  both work), a stated radial band (the ladder reads its own top and
  bottom), and a ball that is not centre cutting.
- **A ball that is not centre cutting.** Each span after the first of a
  level is entered by a plunge along the radius, and a span may start in
  stock the level above left (a held end, a pass's first station). Rather
  than prove each plunge's column clear, the ladder refuses such a ball by
  name. Ball-nose cutters are centre cutting as a rule, so this costs
  little and never plunges a non-centre-cutting ball into material.
- **The run is shared with Rotary Flow.** The level loop, the top of the
  ladder, the notes said once and the join moved from
  `rotary_flow_ladder` to `rotary_ladder_run`, with the kind's name as a
  parameter. Rotary Flow's words and moves are the same: its pins
  (`rotary_flow::stepdown*`) run unchanged.
- **With no stepdown the moves are the same.** Pinned by
  `catalog_multiaxis_guided::regenerates_the_saved_moves_bit_for_bit` (the
  shipped Guided case regenerates its saved moves bit for bit) and the
  whole Rotary Guided kernel suite. On the kernel, a stepdown deeper than
  the stock (one level) gives the moves of `rotary_guided_leave` itself,
  move for move.

- **Each chord that ends on the floor is split by its turn.** The hold
  moves stations, so a chord between two held stations dips under the
  floor by its own sagitta, `(F + r)(1 - cos(turn / 2))`. The walk bounds
  each chord against the part, nearer the axis, not against the floor:
  under a steep guide over flats (a hexagon of apothem 7 at a 40 mm lead,
  about 9 degrees a station) the held chords dipped 0.03 mm under their
  floors (found by the internal pre-review). After the span split, each
  chord with an end on the floor cylinder is split into pieces that turn
  at most the angle whose sagitta at the chord's larger radius is the
  walk's own chord budget, `min(tolerance, 0.01)`; the new stations are
  held too. The air skip has already read the whole chords, so the split
  changes no skip, and a chord with both ends off the floor (the plan's
  own) is kept. Pinned:
  `a_steep_guide_over_flats_keeps_every_chord_outside_its_floor`, and the
  floor along every chord of the oval's levels, both within that budget.

**What waits for #7660.** Nothing. This is the turn split #7660 makes for
Parallel, applied only to chords that end on a floor, written here for
Guided's spans (a dozen lines) rather than shared with an unmerged PR.
Guided needs no guard slack: its finishing pass passes `prove_path` with
none. A later change may fold the two splits into one shared helper.

**Long chords.** Guided's chords are the walk's, made before the hold.
A chord with both ends off the floor stays one chord on every level. A
chord that ends on a floor is split by its turn only, so a long chord
along a flat that barely turns about the axis stays one chord there too.

**With "Do not touch" (#7493, merged).** `link_passes` reads a pass
band clip, then `held_spans` (hold, span split, turn split), then the
keep clip, so the keep-out trims the very stations a level cuts.
`rotary_guided_ladder_avoiding` builds one keep-out from the spec as the
grown ball reads it (`grown_keepout`, as `rotary_guided_leave_avoiding`
does) and gives it to every level and to the joins between levels. So
each level keeps clear exactly as the finishing plan does: its held
spans stop short of an item and go on after it, and every Lift and join
on the raised cylinder is read against the item and refused by name
where it comes too near. A level the keep-out leaves with nothing is
dropped with the level's note, not refused; the finishing entry keeps
its "every pass comes within" refusal. Pinned by
`stepdown_avoid::every_level_keeps_clear_of_the_patch_and_no_link_crosses_an_item`:
every centre of every level and link keeps the real ball plus the
clearance, the swept full tool hits nothing, and a plate up the radial
where the links run is refused by name. To keep `rotary_guided.rs` at
400 lines after the merge, `along`, `span` and `radius_within` moved
verbatim to `rotary_guided_extent.rs`, the same file #7506 adds, so the
two PRs make the same move.

**With #7506 (the tangential lead, open).** It changes the same entry,
`Loop` literal and pass loop, and adds the same `rotary_guided_extent.rs`.
Whichever merges second keeps both fields, and the lead driver takes
each held span's hop as it takes an air split's.

**Dropped.**
- Planning the passes once and holding them per level, as #7660 does for
  Parallel. Guided walks each pass inside its emit loop, and separating
  the two moves the same lines #7493 and #7506 change. Each level plans
  again, as Rotary Flow's do on `main`: the same moves, `n + 1` plans.
  The follow-up "plan the pattern once and hold it per level" that #7470
  names covers both kinds.
- Re-reading the equator-contact guard at each held centre: on the
  drop's own line it cannot bind, so it would be a guard with no case
  to pin.
- The spiral end links on the roughing levels: they would ride the end
  ground at the part, under the level's floor.
- The Passes-tab fields, the project file and MCP in this PR: slice 2.

**Cost to change later.** The in-process stock replaces the air test's
body in `rotary_ladder` for every kind. Slice 2 adds the fields and one
generate-arm branch; the kernel's API (`rotary_guided_ladder`, `Ladder`)
is final.

## Slice 2: the operation, the file, MCP and the Passes tab

**Decided.** `OpParams::RotaryGuided` gains `stepdown: Option<f64>` and
`max_passes: Option<u32>`, Rotary Flow's two fields (#7470) by name,
meaning and door. With a stepdown the generate arm
(`rotary_guided_arm`) calls `rotary_guided_ladder_avoiding` with the
operation's "Do not touch" items and its stock to leave; with none it
calls `rotary_guided_leave_avoiding` as before. The kernel is slice 1's,
unchanged: this slice adds no motion code.

- **The door.** `sane_rotary_guided`: a stepdown above 0, a cap of 1 or
  more, and a cap only with a stepdown (it caps nothing else). The field
  refusal names `stepdown` and `max_passes` by key (the shared POSITIVE
  and AT_LEAST_ONE rows), and `cap_problem` names a cap with no stepdown
  for Rotary Guided as for Rotary Flow.
- **The file.** Two additive keys on the `rotary_guided` arm,
  `#[serde(default, skip_serializing_if = "Option::is_none")]`. The file
  version does not step: unset writes nothing, so every older file opens
  and resaves as before (pinned on the pre-#7409 Guided fixture, key for
  key, and by the round trip). An older build that reads a file with the
  keys ignores them (the DTO has no `deny_unknown_fields`) and cuts one
  full-depth pass: the program is the finishing pass of a build that has
  no ladder, proved as such, never a thinned ladder.
- **The digest.** The stepdown and the cap append their own tagged bytes
  only when set, so every op without them keeps its hash (no op goes
  stale on upgrade) and an edit to either regenerates.
- **MCP.** No tool code: `list_operation_types` traces the DTO's
  optional keys, and `add_operation` / `edit_operation` read the params
  through the same DTO and door.
- **The Passes tab.** The shared `stepdown_rows` of Rotary Flow, with the
  hint's last sentence now the kind's own (`needs`): Guided needs the
  setup's stock and a centre-cutting ball. The cap row shows only with a
  stepdown and is cleared when the stepdown is.

**The options of the kind with a stepdown.**
- Lateral shift: proved in slice 1 (the soundness pins run "shift 0.4"),
  and pinned here end to end on the stated axis (generates, verify
  silent).
- Lead and lag: refused by the kind's own radial-pose law
  (`validate_own`), with or without a stepdown; pinned with a stepdown at
  the operation (`a_lead_or_lag_with_a_stepdown_is_refused_by_name`).
- Max tilt: Guided poses the tool on the radial, so the tilt limit never
  binds; it is read as before.
- Spiral end links and the radial band: refused by the ladder (slice 1),
  but the operation has no field for either (the arm passes the default
  one-way links and no band), so no user path reaches those refusals.

**Kept from slice 1, open for the maintainer.** A ball that is not
centre cutting is refused outright with a stepdown (rather than proving
each span's plunge column clear), and a level that the "Do not touch"
items leave with nothing is dropped with a note rather than refused.
Both stand as slice 1 merged them; the PR asks whether either should
change.

**What stays open after this slice.** The issue's Expected 3, last
sentence: the stock left by the setup's earlier operations. The air test
is the shared one in `rotary_ladder` (`Air`), so the change #7511 tracks
for Rotary Flow replaces it for Rotary Guided too; #7511 carries a note
that it covers both kinds.

**With #7506 (the tangential lead, merged).** Both fields are kept
(`pass_lead`, and `stepdown`/`max_passes`) in the variant, the DTO, the
door, the digest and the page. **A stepdown with a tangential lead is
refused by name** in `rotary_guided_ladder::refuse_own`. A lead is
proved against the part grown by the stock to leave, its keep-out and
the tool's column over the part (`plan_in` / `plan_out`), never against
the stock the levels above left. Its arc runs up to its radius past the
span start; at a pass's first station that is past the part's end,
where the bar stands at its full radius because no level cuts there, so
a deep level's lead would sweep stock more than one stepdown deep, its
shank read against the part only. Nor is the arc held outside the
level's floor: where the pass climbs off the floor at a span start, the
arc behind it dips under the start's radius. To lift the refusal: read
each lead (ball and column) against the in-process stock the levels
above left (#7511 tracks that stock), and hold its arc outside the
level's floor, with pins for both. Pinned:
`stepdown_refusals::each_refusal_of_the_ladder_is_named` (kernel) and
`rotary_guided_stepdown::a_tangential_lead_with_a_stepdown_is_refused_by_name`
(operation; the same lead without a stepdown still generates).

**Dropped.** A separate stepdown hint row for Guided: the shared row's
`needs` sentence is the only difference.
