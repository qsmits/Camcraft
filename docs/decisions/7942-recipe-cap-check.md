## #7942 - The cap check of the trochoidal recipe names each bad cap

**Decided.** `cap_of` in `crates/pathkernel/src/recipe_trochoidal.rs` refuses
with `RECIPE_BAD_CAP`, before a stage runs, in two more cases:

- the cap is at or below the helix radius of the entry. Before, the boundary
  field refused with `FIELD_TOO_SMALL` ("touches a wall"), and no wall was near;
- the first front (the cap plus the step) is at or above `MAX_DIST_COORD`.
  Before, the distance stage refused with `BAD_DIST_INPUT`, which does not name
  the cap.

The text of `RECIPE_BAD_CAP` names the two limits, and the refusal has a fix.

**Why these limits.** They are the limits of the stages: the boundary field
refuses `R <= r0`, and the distance stage refuses a first front that is not
below `MAX_DIST_COORD`. Thus no input that had a plan is refused now. The
issue names the cap itself as the upper limit; the check reads the cap plus the
step, because a cap one step below the limit had the same wrong text.

**The default helix radius.** With no typed radius the entry takes half the
tool radius. The recipe repeats that rule of the seed stage
(`entry/seed.rs`), and a law pins it. Dropped: a shared helper in the entry
stage, because a recipe change does not change a shared stage (**Path kernel
on main**).

**The default cap** has the same check: a helix radius of 2.5 x the tool
diameter or more is refused with the cap text, and the fix names the helix
diameter.

**Cost to change later.** Low. One function and its laws; no caller.
