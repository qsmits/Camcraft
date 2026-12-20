## #7566 - Rotary side contact, slice 1: the lateral drop (part of #7565)

**What was decided.**

- A kernel function, `multiaxis::rotary_side_drop::side_drop`, takes the
  facets, a stated A line, a station (angle about A, axial place, the tip's
  radial place, the side the tool comes in from) and a ball-nose (radius,
  flute length). It returns the smallest lateral shift at which the tool
  touches the part without entering it, the proved pose, and the contact
  on the flute: a `Point`, a `Line`, or `Bridged` with the gap's depth.
- The shift follows #6037's convention: it is measured along `n = d x u`,
  as in `RadialDrop::with_shift`. The tool axis is the station radial `u`,
  so it is always perpendicular to A. That is the only flank pose a machine
  with A about X as its only rotary has.
- The touch is computed in closed form: the ball by `radial_drop`'s face,
  edge and vertex law (the new `ball_top`), the column by a disc sliding
  across the facet clipped to the column's span. The result is not
  trusted. `stamp_link::flank_clear` (the column proof of #6021,
  `column_proved`) proves the column at the plan's floor `r - tol`, and
  `side_move` proves a move between two stations with
  `stamp_between::sweep_proved` (#6232).
- The contact is read from the touching facets' exact points plus a column
  read every `r / 32`. A touch above the flute (`AboveFlute`) and a touch
  only on the ball below its equator (`BallOnly`) are refused by name: the
  side cut lands on the flute or it does not run.
- These fail closed, each by name: a fitted axis (`FittedAxis`), any
  non-finite input (`BadInput("<field>")`), a flute no longer than the
  radius (`NoFlute`), no facets, no contact, a column that is not proved,
  and a move that is in the part (`InPart`).
- The drop's own proof (`Unproved` from `flank_clear`) is reached by a
  line contact at a sub-micron tolerance: `column_proved` runs out of
  its read budget. The obround turned 30° about X (station radial
  `(0, cos 30°, sin 30°)`, tip 5, a 22 mm flute) is proved at a
  tolerance of 1e-3 to 1e-6 mm and refused `Unproved` at 3e-7 to
  1e-9 mm. Pinned by
  `a_column_the_proof_cannot_finish_is_refused_not_trusted`; with the
  check removed that pin goes red and every other pin stays green. So
  under about 1e-6 mm a clear flat can be refused (fail-closed), and at
  that tolerance the verdict can depend on the frame: the unturned
  obround is still proved, because the axis-aligned shell shortcut of
  `flank_clear` decides it before the budget is spent. A wrong column
  top is also caught by this proof: with the top made wrong, the arc
  and the W pins fail with `Unproved`. The move's `Unproved` is reached
  directly (a NaN tip, an axis that is not unit) and pinned.
- Contact heights are read every `r / 32` along the column (0.099 mm
  for a 1/4 in ball), so a line's end can read up to one step off: a
  flat whose edge is at 3.175 mm reads `lo 3.274`. The touching facets'
  own points are exact; only the column reads carry this step.

**The tolerance floor for slice 2.** The operations that will call the
drop pass their own `tolerance`. The rotary kinds default to 0.01 mm,
and the tolerance field shows four decimals (0.0001 mm at the finest
in mm, about 0.0025 mm in inches), so a normal entry stays at least 100
times above the 1e-6 mm edge. Neither the field nor the MCP ranges set
a lower bound for the rotary kinds, though, so a script can pass 1e-7.
We keep the budget: a refusal there is safe, and a bigger budget only
moves the edge. Slice 2 must (1) report `Unproved` per station as a
named refusal that leaves the operation incomplete, never skip the
station silently, and (2) refuse an operation tolerance under 1e-4 mm
when the operation is created, with its own message, so the drop is
never asked for a proof that it cannot finish.

**Why.** #6037's lateral shift is a single constant per operation, so the
contact stays on the ball. Side cutting needs, at each station, the shift
at which the flute first touches. The geometry is in #7565: exact where
the section is straight under the flute, one point on a convex section,
no contact inside a concave one. The kernel never assumes a ruling. It
moves the tool sideways until the tool is clear, and then proves it.

**Verify probe (the open question of #7565).** We ran one side pass
through the app's verdict for the rotary kinds (`operation::rotary_law::rotary_into`,
which `verify::rotary_hits` runs with the app's cell, step and allowances).
The part was the coded obround (two R19 halves, 50 mm flats). The tool was
the project's 1/4 in ball (22 mm flute, 16 mm shank, 32 mm holder). The
pass ran at the kernel's pose along the top flat, tool axis +Y, tip at
Y 10:

- **The flute in contact is read as a cut, not a `ShankHit`.** The
  verdict is silent on the finished part, and under 0.3 mm and under
  1 mm of finish stock. (The probe ran a 40 mm pass. The pin runs a 20 mm
  pass on the finished part and under 1 mm of stock, to keep it short.)
- The law does read the pose. The same pass slid to its tip at Y 0 puts
  the holder into the R19 arc, and it is reported as one `ShankHit` on
  the part. The kernel itself refuses that station (`AboveFlute`): from
  that tip the flat runs 25 mm up the 22 mm flute. Both results are pinned in
  `rotary_law_tests::a_flute_in_side_contact_reads_as_a_cut_not_a_shank_hit`.
- **A limit for slice 3:** the law does not judge the flute itself
  against the part. The same pass (40 mm, under 0.3 mm of stock) moved
  0.05 mm and then 0.5 mm into the flat was still silent. At 2 mm it was reported only because the shank
  then met the arc. The radial field carves with the flute and convicts
  only the shank and holder bands. So for side passes, the kernel's own
  proofs (`flank_clear`, `side_move`) are the only gouge guard. Slice 3
  must keep them on every emitted move, and must not rely on verify to
  catch a flute that is in the part.

**Join with PR #7506.** The real-tool column (`rotary_lead::Body::of`, the
shank and holder as capsules) is not on `main`. This slice reads the
column above the flute at the ball's radius, out to the shell's exit.
That is exact for a straight shank of the ball's diameter, but it does not
cover a wider shank or the holder. When #7506 lands, its body replaces
the plain column in `side_drop` and `side_move`. Until then a wider
holder is caught only by verify's band check, as the probe shows.

**Considered and dropped.**

- Searching for the shift by bisection on the proof. The set of shifts
  that are clear is not monotone (a thin part has air on both sides), so
  a bisection can land on the far side. The closed-form top is exact, and
  the proof checks it.
- Returning a contact that is on the ball as a result. The issue asks that
  the flute land. A ball-only touch is today's tip contact, and slice 2's
  rest note will name it.
- Using the user's STEP parts as fixtures. The coded obround has the oval's
  section (R19, 50 mm flats), and the W section stands in for the lobed
  part's valley. Both are exact, and an independent point-in-polygon check
  reads them.

**Cost to change later.** The function is new and nothing calls it yet. The
shift sign and the height datum (from the tip) are the parts slice 2
builds on.
