## #8432 - An imported vise with a known mesh error is judged by its real faces

**Decided.** A fixture whose mesh error is recorded (reduced fidelity) and is at
most 0.1 mm is judged by the carried-fixture gate with its real faces instead of
the box round it, on a stock with continuous history. The recorded error only
chooses the judge: at or below the limit the mesh judgement reads; above it,
unknown, or on a stock without continuous history (#8467's second review) the
box verdict stands, and the refusal then says that the box was judged - the
recorded error, the stock, or a mesh that refuses to run to its end - and what
helps: a larger facet budget and a new import, or a finer export from the CAD
system. The limit is the constant
`MESH_JUDGE_MAX_CHORD` (0.1) in
`crates/app/src/fixture_carried/mod.rs`. Every line of the mesh judgement and every
rectangle trim keeps `CARRIED_CONTACT_TOL` (0.01 mm): the error never widens a
contact allowance.

**Why.** The issue records the correct job refused: a vise imported as one closed
mesh with a recorded mesh error was judged by the box round the whole vise, and
that box fills the space between the jaws - "5.00 mm deep" (the jaw height) on a
job that holds the part correctly. The same vise with no recorded error posts.
The mesh already carries the real faces; the recorded error says how far they can
be trusted. Letting the mesh judge at that error - with every tolerance where it
was - makes the correct job post, and the box stays the verdict above the limit.

**The first cut's widening, and why it is gone (the BLOCKER of #8467's review).**
The first cut joined the error to the SIDEWAYS contact allowance only: the four
lines beside each column's line and the trim of the rectangles between the
columns sat at `CARRIED_CONTACT_TOL + error` (the `side` parameter of
`crates/app/src/fixture_carried_mesh.rs`). The review of that cut measured a lip
on a column's line: on stock without continuous history (source-only model
stock) the boundary scan returns at once, the widening is the only defence, and
a lip up to twice the tolerance plus the error wide (0.22 mm at a 0.1 mm error)
centred on the column's line misses all four widened lines - one clear line
acquits the column and the lip posts 4 mm into the part. At `side = 0.0` every
such lip is refused at its depth. The widening is therefore removed, parameter
and all, and the proof the review asked for is that no line moves. Pinned by
`a_lip_on_a_column_line_is_refused_whatever_the_recorded_mesh_error` and
`the_clear_nest_on_open_stock_is_held_by_the_open_stock_law_and_by_the_box`.

**Considered and dropped.**
- Keeping the widening for the stock with continuous history only: dropped -
  the review's 44 probe cases read the same verdict with and without the
  widening where history exists, so the parameter could only ever matter on the
  stock without history, where it is the BLOCKER itself.
- Widening every contact tolerance, the depth verdicts included: dropped - the
  issue says "sideways only", and a widened depth verdict would let a floor or a
  lip buried in the part post. Pinned by
  `a_nest_0_15_mm_into_the_stock_is_refused_past_the_mesh_error`.
- A larger limit, or no limit at all: dropped - the issue proposes 0.1 mm; past
  it the faces are no longer the shape, and the box is the honest verdict.
- Joining the seat check (`seat_check_inside`) to any widening: dropped as out
  of scope - the seat check judges at the standard tolerance, with its own
  allowance law untouched. With the widening gone, both doors read the same
  tolerance by construction.

**The wall on stock without history (the BLOCKER of #8467's second review).**
The review of 08e783992b measured a side wall standing in the part by 0.05 to
0.175 mm on a carried stock without continuous history: the boundary scan
returns at once there, only the column lines and the rectangles between them
judge, and a wall that reaches no column line is not seen - the gate was empty
at a 0.1 mm recorded error, while `main` refuses it (its code keeps the box for
each recorded error). One rule closes the class: a fixture with a recorded
error keeps the box on a stock without continuous history (`has_continuous_history`
false inside the box branch of `fixture_judge`). A stock with history still
judges the real faces at the recorded error - the review's flipped-hat probe
refuses a wall from 0.025 mm. The no-error column of the review's table is the
same hole on `main` today (#8503, its own issue); this PR did not change it - the port below closes it.
Pinned by `a_side_wall_in_the_part_on_open_stock_is_refused_with_or_without_a_recorded_error`
and the 0.1 mm row of `a_lip_on_a_column_line_is_refused_whatever_the_recorded_mesh_error`.

**What this change lets through, with its size.** On a stock with continuous
history a fixture with a recorded error of at most 0.1 mm is judged by its real
faces: real steel can stand in the part by up to the recorded error plus the
0.01 mm contact tolerance and the gate stays empty. Measured (the second
review, on `flipped_hat()`): a round pin of radius 20 mm with 32 sides on a
plate, the facets only touching, the round surface of the real pin 0.096 mm in
the part - the gate is empty at a 0.1 mm error and refuses at 0.11 mm. A vise
has flat jaws and `seat_check_inside` already allows the known error at an
uncut stock, so this reads as a good choice; #8432 says the maintainer decides
a change that loosens a safety check, so one `ASK:` went to the maintainer
session (the comment on this PR).

**The visible warning on the accepted post (#8467, the maintainer's answer).**
The maintainer accepted the change above with a visible warning (his line on
PR #8467: the warning "names the recorded error, it is shown where the post is
accepted, and a test pins it"). So one carried fixture whose real faces judged
the verdict the post accepted now rides a warning line: `setup '<name>':
fixture '<name>' was judged by its real faces against the stock carried from
setup '<name>'; the recorded mesh error is <c> mm, so real steel can stand in
the part by up to about that error`. It travels the two channels the seat
check (#8305) uses: the gate report (`GateReport::warnings`, stable kind
`fixture_mesh_judged`, and `GateReport::mesh_judged` for the per-setup read)
and the accepted post itself (`Posted::warnings`, the same stable kind - the
post's `FixtureMeshError` reads the one constant `MESH_JUDGED_KIND`),
so every surface that reports the post shows it. One scan of
`carried_fixture_verdicts` gives the refusals and the warnings together - no
second history read. A fixture with no recorded error (the default fidelity)
warns nothing: there is no error to name. Pinned by
`the_accepted_mesh_judged_nest_warns_with_its_recorded_error` and
`the_full_fidelity_nest_warns_no_mesh_error`.

**Cost to change later.** Small: the limit is one constant, and no tolerance
moves with it. Moving the limit, or re-opening a widening with its own pins, is
a short diff; the pins above are the ones that turn red. The warning text is
one format string in `carried_fixture_verdicts_with`.

**The review fix: the split, and the one kind name (the third review of this
branch).** The review of head `0ef5698ac7` found three things; this branch
fixes them in one commit.

- *The size blocker (the 400-line law).* The gate wiring and the post texts
  moved out of `posting.rs` into their own module,
  `crates/app/src/posting_mesh_judged.rs`: `carried_clause` (the one scan:
  the refusals and `mesh_judged` together), `warnings` (the gate's warning
  lines) and `texts` (the per-setup read a post file takes). `posting.rs`
  ends at its size on `main` again, and the new tests moved out of
  `carried_fixture_shape.rs` into three files of their own, each wired
  through the `files_c` test root: `carried_fixture_mesh_error.rs` (the
  flipped-hat verdicts and the refusal advice, 337 lines),
  `carried_fixture_mesh_judged_warning.rs` (the warning and its two
  channels, 305 lines) and `carried_fixture_mesh_open_stock.rs` (the
  source-only stock world, 361 lines). The three files hold the 11 tests
  together, and each is rustfmt-clean. The new module is 58 lines and
  `posting.rs` ends at exactly 1561 lines again (4 lines added and 4
  removed against `main`: no growth). Each file sits at or under the
  "about 400" range - 110 of the 1580 app test files on `main` are already
  over 400 lines, and the law bars growth, not a first file at the seam.
  Dropped: keeping the wiring inline in `posting.rs` in a shorter form - the
  review order for this fix is that the file does not grow, and a new module
  is the domain seam the law names. Dropped: one test file for all ten
  tests - rustfmt formatting of the copied helpers took that file past 400
  lines, and the split gives each domain its own file.
- *The kind mismatch.* The gate report warned `fixture_mesh_judged` while
  the post's channel warned `fixture_mesh_error`: two names for one warning,
  and the constant's own contract says both channels read it. Chosen: one
  name, `fixture_carried::MESH_JUDGED_KIND`; the post's `FixtureMeshError`
  reads the constant. Dropped: unifying the other way (the constant becoming
  `fixture_mesh_error`, the enum-sibling pattern) - both strings are new in
  this PR and no client reads either yet, and "judged" says what the warning
  is: the mesh judged the fixture; it is not an error of the post.
- *The unpinned wiring (the surviving mutation).* Replacing the post's
  `mesh_judged` argument with an empty list kept every test green. Chosen:
  an end-to-end pin through the real post door -
  `the_post_carries_the_mesh_judged_warning_with_its_stable_kind` posts the
  accepted nest and reads the warning out of `Posted` under the one kind
  name - and `the_box_refusal_names_the_recorded_cause_and_its_advice` pins
  the refusal's advice wording: a 0.101 mm error with the evaluation-cap
  cause names the re-export, and the file's stated tolerance does not move
  that advice. Dropped: end-to-end tests of the `post_per_op` and
  `post_mounts` doors too - all three doors pass the same `texts` read into
  the same `posted_warnings`, whose order and kinds a unit test keeps; the
  end-to-end pin covers the wiring the mutation showed.

Two notes of the same review stay as they are, on purpose: a spent mesh-visit
budget is a partial box judgement (the `budget > 0` guard of
`fixture_carried`, commented at the site), and the Agie and preview contexts
do not carry the mesh warnings - the gate report does, and every surface that
reads a `Posted` shows them.
## #8467 - the port into main's rewritten gate.rs

*The merge of the two verdict laws.* `main` rewrote `fixture_carried.rs`
into `fixture_carried/mod.rs` + `gate.rs` (#8503: the open-stock rules, the
early clear, the one-cell span). This PR added the mesh-error gating on the
old file. ORDER 173674 (coor, verified sender): port both, "keep every
refusal of main and every refusal of the PR; where both speak, the stricter
one wins. Pin each with a test." Chosen: one `fixture_judge` that keeps
main's box path and open-stock rules verbatim, and lets the PR's mesh gate
choose the judge - recorded error `None` judges by the mesh (as both sides
did), a known error at or below `MESH_JUDGE_MAX_CHORD` on stock with
continuous history judges by the mesh (the maintainer-blessed feature), and
an unknown error, an error above the limit, or stock without history keeps
the box verdict (the PR's BLOCKER fix). A mesh verdict can never acquit what
main's open-stock rules refuse: the `OpenStock` hold of `main` stands on the
mesh path too. Dropped: keeping the PR's clear verdict where main refuses
(open stock) - that is the looser reading and the ORDER forbids it; and
keeping main's "any chord judges by the box" - that would drop the feature
the maintainer approved at review. The one behaviour change of the port is
the stricter one: the no-error column of the open-stock case now reads
main's open-stock law instead of the PR's mesh acquittal; the PR's own test
comment had already named that column as main's hole (#8503), and the port
closes it.
