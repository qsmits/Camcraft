## #8835 - 2D Contour: a Helix transition into a new column goes down one stepdown at a time

**What was decided.** Three changes on the bore side of a 2D Contour, where the
level transition is Helix and the first entry is not:

1. The helix starts at the top of the material, because no level opened its
   column. Each of its turns now drops at most one stepdown, also where the
   stated pitch is larger. A smaller stated pitch is kept.
2. Beside a "Do not touch" item, the link from the orbit to the lead-in can
   cross the core. The plain helix is flown on a copy of the path, and the link
   is read over the stock that this helix leaves. Where the link is over more
   than one stepdown, `step_to_orbit` cuts the orbit and the link one stepdown
   at a time, as it does for a moved orbit of a Helix entry since #8529. Where
   it is not, the plain helix stands.
3. An extra pass of such a helix also drops at most one stepdown in each turn.

**Why.** With no stated pitch, a helix drops up to two radii in one turn. From
the top of the material to the second level this was one turn of two
stepdowns: 8.0 mm with a 4 mm stepdown. The issue reports it beside a "Do not
touch" item. The measurement shows that the item is not the cause: the same
contour with no item cuts up to 8.0 mm too. The item adds the second fault:
the link at depth crosses the core that no level cut.

**Why the link is read first.** The first version of the fix stepped down each
new orbit. The review of PR #8859 found that this cut deeper than `main` at
some places (4.625 and 4.800 mm, `main` 4.500 mm), and that it added moves
beside the item where `main` was already within one stepdown. The deeper cuts
came from the extra pass: with a plunge height it dropped up to 7 mm in one
turn, and the next turn met its steep floor. Thus point 3.

**Cost.** Where the link did cut two stepdowns, the path now has more moves
beside the item: the extra passes. This is by design. The proof of
the link rounds to the safe side. So a thin strip of standing stock, which a
grid of 0.25 mm does not show, also gives the extra passes. With a plunge height, an extra pass can have one more
turn in its own orbit.

**Dropped.** A refusal of the transition: the part can be cut safely. A limit
on each helix: a helix into an opened column drops one stepdown (and the
plunge height in air), so its cut is one stepdown with any pitch. A flat turn
at the end of the helix: that is #8658.

**Not changed here.** The extra pass of a Helix *entry* keeps its steep floor.
That is #8658, and PR #8807 has the fix for it. The two changes were not run
together. The PR that merges second must run the probe again. The two conflict in
`stamp_modules.rs` and `contour_avoid_ring_start.rs`, where each side adds
lines.

With no item, the link from the orbit to the lead-in could still cut two
stepdowns, for each lead. That is #8870, which cuts it in steps. The level arc of the Arc entry itself was #8537
and is not part of this change.

**Saved projects.** The scoped salt `stamp_8835` takes a bore-side 2D Contour
with a Helix transition under a Ramp, Plunge or Arc entry. Its cache reads
Stale once. Each other operation keeps its stamp.

**Cost to change later.** Low: `pitch_of` in `contour_bore.rs` and one
condition in `contour_avoid_emit.rs`.
