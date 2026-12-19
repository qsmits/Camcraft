## #7645 - A hole pick on a counterbore wall, rim or step finds the stepped hole

**What was decided.** Recognition folds a stepped hole into its narrow bore
and keeps only its widest ring (a D15 / D11 / D6.6 double counterbore keeps
the D6.6 bore and the D15 ring; the D11 step is in neither). A manual pick
now takes a stepped hole when the point lies anywhere from the narrow wall
out to the ring's wall, over the depth of both (`on_stepped_hole`). For a
Bore, the picked stepped hole is listed as the ring that opens at its mouth,
through the same `take_rings` that Detect holes uses, and the pick's notes
name that ring; a ring at the far end is refused with Detect's own sentence.
A Drill lists the narrow bore, as Detect does.

**Why.** The tester's picks on the D11 wall, the D15 wall, the step face and
the top edge were all refused as "on no round Z-axis hole", while Detect
holes listed the hole. A pick and Detect must list the same thing. A pick
lands on a surface, and no other surface of the part lies between the narrow
wall and the ring's wall over that depth, so the span names the hole without
doubt; two holes whose spans both take the point are still refused by name.

**Dropped.** Keeping each middle step in recognition (a list of steps on
`Hole`): it changes the shared recogniser and every reader of `Hole`, for a
pick that needs only the outer bound. Accepting only round walls (not the
flat step face): the issue lists the step face as a natural click, and it
names the same hole.

**Cost to change later.** Local to `crates/app/src/operation/hole_pick.rs`;
if recognition keeps each step one day, `on_stepped_hole` can test each step
wall instead of the span.
