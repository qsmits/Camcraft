## #9213 - 2D Contour: each turn of a helix closes on its own start

**What was decided.** The bore side of a 2D Contour flies `helix_closed`: each
turn of the helix ends on its start as it is. The other operations keep
`helix_about`, which snaps the turns between the first and the last one to the
1e-6 mm lattice.

**Why.** The start of that helix can be off the lattice. In the hole of the
issue it is the centroid of the widest room (Y -1.108438666666667). In other
turned holes it is the start of the lead-in. The snapped turns then made a
second polygon of the same circle, and the chords of the two crossed. The helix
of the next level goes down on the same circle, so the crossing law refused its
start over the floor above. It was fed straight down to that floor first. That
floor is the steep last turn of the helix above, and the next turn cut more than
one stepdown.

**Dropped.**

- To snap the widest room only, as the pocket (`helix_apart`) and the 3D ladder
  (`descent_place`) do. It repairs the jobs of the issue, but 64 of the 192 jobs
  of the pin still had two polygons, from the start of the lead-in.
- To snap the start of the lead-in too. The lead begins there, so the helix
  would need a link move of less than a micron.
- To change `helix_about`. Pocket, Circular and the 3D ladder fly it too, and
  their near points could move by 0.5 micron. Each would need a stamp. (When
  this was written, no deep cut was known there. A Circular vault has one:
  #9231 repairs it with its own stamp.)
- To widen the touch distance of the crossing law (1e-9 mm). The verifier uses
  the same distance, and a wider one can hide a crossing that is real.

**Saved projects.** The scoped salt `stamp_9213` takes each bore-side 2D Contour
that flies a helix, by its entry or by its transition. Its cache reads Stale
once. No path of another operation changes.

**Limit.** A helix that really crosses an earlier entry is still fed straight
down to the plane above, and starts on that steep floor (#8658, #8924).

**Cost to change later.** Low: one function in `entry.rs` and its four calls.
