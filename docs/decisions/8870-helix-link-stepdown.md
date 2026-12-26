## #8870 - 2D Contour: the link from a Helix transition to the lead-in is cut one stepdown at a time

**What was decided.** On the bore side of a 2D Contour, a Helix transition
can go down in a column that no level opened. Where its link to the lead-in
crosses stock of more than one stepdown, the helix stops at each plane that
the stock asks for, cuts the link there, comes back on that cut and goes on
down (`contour_new_column.rs`).

**Why.** The rings cut only their own band. With a Perpendicular lead of 3 mm
or more, a wide helix cannot close on the lead-in's start. The link then fed
across the core at full depth: 8.0 mm with a 4 mm stepdown. The fault is not
only that lead's. In a pocket that is not a square, the link is also deep with
a Linear, Arc or Tangential lead, or with no lead. Thus the code does not read
the kind of the lead.

**How the need is read.** The stock proof of #8397 (`stock_planes`) reads the
path after the helix, because the helix opens the first part of the link. Read
before the helix, the proof asked for a pass that a small helix does not need.

**Beside a "Do not touch" item nothing changes.** `transition_link_is_deep`
(#8835) flies the helix on a copy of the path to see if its link is deep. That
copy now cuts the link in steps, so the check takes such a cut as "deep", and
`step_to_orbit` makes its passes as before.

**Dropped.**
- `step_to_orbit` (the way beside a "Do not touch" item): it lifts to the
  clearance plane and enters again for each pass. The new way stays down.
- A helix at a different place: a wide helix has no place that closes on that
  lead-in, and each level of a band must take the same place.
- A refusal: the part can be cut safely.

**Cost.** Two feeds more for each extra plane, only where the link is deeper
than one stepdown.

**Saved projects.** The salt `stamp_8870` has the scope of `stamp_8835`. It is
a second salt, because a cache that was made with #8835 alone holds the deep
link. Such a cache reads Stale once.

**Cost to change later.** Low: one module and one call in `helix_onto`.
