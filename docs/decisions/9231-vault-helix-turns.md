## #9231 - Circular: the helix of a vault ring closes on the ring's own point

**What was decided.** A Circular vault with Pass start Outside or Inside flies
`helix_closed` (#9213): each turn of a ring's helix ends on its start as it is.
The flat disk, Pass start Auto, Bore and Pocket keep `helix_about`. (#9237 moved
Pass start Auto to `helix_closed` later.)

**Why.** The start of that helix is a point of the ring. About a center off the
1e-6 mm lattice (Y 10/3) that point is off the lattice too. The snapped turns
made a second polygon of the same circle, and the chords of the two crossed. The
crossing law refused the start of the next helix over the floor above, so it was
fed straight down to the steep last turn of the helix above. The next turn cut
2.76 mm with a 2 mm stepdown.

**One job is refused now.** With helix radius 3, stepdown 2 and center Y 10/3
the job posted with the deep cut. It is refused by name now, and about Y 0 it
posts. The innermost ring has radius 3, equal to the helix. About Y 10/3 the
start of that ring is 0.33 nm off its place on the lattice, and `tangent_center`
permits 0.1 nm. The ring enters on a ramp in place of the helix, and that ramp
crosses the helix of the ring around it. Before, that helix started lower, and
the two did not share a depth.

**Dropped.**

- To permit 1 nm in `tangent_center`. The job then posts at one stepdown. But
  this loosens a tolerance of a room proof, so it is a separate decision and a
  separate issue.
- To close the helix of the flat disk too. Its second helix is also fed straight
  down about such a center, but no cut over one stepdown was found in 360 jobs.
  It would move paths that are correct.
- To change `helix_about` for each caller (the reason is in #9213).

**Saved projects.** The scoped salt `stamp_9231` takes each vault with a set Pass
start that can fly a helix: each entry but Plunge, and each Helix transition.
Those are the jobs for which the generator has a helix radius. A helix also
stands in for an Arc or a Ramp entry that does not fit. With an Arc entry and a
tool that is not centre-cutting, the old path was 2.78 mm deep at a 2 mm
stepdown (review of #9262). Its cache reads Stale once.

- Dropped: to read `center_cutting` of the tool and salt only those Arc jobs. It
  makes fewer paths Stale, but it must follow each fallback of the entry
  planner, and a missed one leaves a deep path Fresh.

**Limit.** A vault with Pass start Auto opens each ring at the floor of its outer
neighbour. It cuts up to 6.1 mm with a 2 mm stepdown, about a center on the
lattice too, and it posts. That is a different cause with its own issue, and
this change does not touch it.

**Cost to change later.** Low: one line in `descent.rs`.
