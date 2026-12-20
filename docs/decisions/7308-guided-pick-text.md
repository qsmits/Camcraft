## #7308 - say on Rotary Guided's Geometry tab what a guide pick is

**Decided:** the Selection group of the Geometry tab starts, on a Rotary
Guided operation only, with one line in plain (not dimmed) text: "Pick
the guides: edges that run along the part in the direction the passes
go - not an end loop or rim (Rotary Flow takes those)". Its hover tip
gives the whole rule: a guide runs one way along the axis, an end loop
turns back along it and is refused by name, pieces that share an end
join into one guide (Ctrl/Cmd+click adds one), and a tangent seam of a
STEP model is pickable only when the model has its B-rep face table
(import it again). The line and tip live in `rotary_guided_page.rs`
(`PICK_LINE`, `pick_tip`, `pick_row`); `geo_page.rs` calls `pick_row`.

The two guide-shape refusals of `rotary_guided_twist::read_guide` keep
their names, conditions and numbers. Only their advice changes, to one
shared text (`PICK_ALONG`): "pick an edge that runs along the part in
the pass direction, not an end loop or rim" (turns back), and "pick a
longer guide: an edge that runs ..." (spans less than one ball
diameter). A square end rim spans nothing along the axis, so it gets
the second refusal; the advice now fits it too. The user guide quotes
both texts.

**Why:** the user moved the two end rims picked for Rotary Flow to
Rotary Guided and got the "turns back along the axis" refusal. The
refusal is correct, but the page never said what to pick, and the old
advice ("pick a guide that advances one way along the axis") did not
name the edge to pick. The only guide text was a hint on the Passes
tab, which the kit shows as the hover of the row above it.

**Dropped:**
- A line for every kind (Rotary Flow's rails, and so on): out of scope;
  each kind can add its own line through the same call.
- A refusal at the pick door for an end loop: the pick of one piece of a
  seam is normal mid-pick, and generation already refuses by name; a
  pick-time refusal would also block a guide built piece by piece.
- Moving the Passes tab hint to the Geometry tab: it says how the guides
  steer the passes, which belongs with the pass settings.
- Loosening or changing either guard: the refusal is correct.

**Cost to change later:** low. One constant and one function for the
line; one constant for the refusal advice, pinned word for word by the
motion refusal suite.
