## #7363 - A side-on level flat cut is read through its one section: exact arc rays, region proofs for arcs and any line, halves across path ends

**Decided.**
- `Cut::keep` reads a level flat arc piece side-on in closed form (`carry_side_section::LevelFlatArc::chord`), the way `Profile::flat_span` already reads a straight one. The ray's removal is the chord of the arc's section between the floor and the flank top: the two end discs and the annulus `|rho - rad| <= r` over the arc's bearings. A ray on the floor or on the flank top loses nothing (the floor tie stays material, as `flat_tie` keeps it). Helical pieces and other tools keep the bisection.
- `side_uniform_remove` (the side-on region proof of `cut_effect`) now proves arcs and lines at any heading, not only a line square to the ray. Its interval is the section's chord on the region's two extreme lines (each end disc, the ring and the capsule on their own), kept only once the rectangle it spans over the region passes the upright prune's own tests (`box_in_arc_sweep`, the capsule's corners). It reads one stencil offset at a time, as the upright `rect_in` does: an eroded point loses what any one offset loses. An arc is proven with its whole move's arc, as the upright prune does: its pieces together remove it.
- `classify_region` reads a region that crosses the end of a side-on path (the world line where a line's section ends and the next arc's begins, or a level's floor plane) as its two halves, up to four splits, and keeps the halves' answer when it is tighter.

**Why.** On a side-on carry a ray runs parallel to every level cut's floor. A ray in an arc's floor plane is the same hair outside the solid along its whole length, so the bisection could never prove an interval and spent the ray's whole budget (100,000 steps) on one cut. The scan then charged the region's whole reach: the block depth printed for a jaw that touches the wall. Classify could clear nothing beside a side-on arc, so every check near a contour corner went down to its leaves and met such a ray. The closed form removes the failure; the region proofs and the halves make a contact check finish in milliseconds (release: 6.5 ms for the parallels of the synthetic case, 0.5 ms for the jaw 0.05 mm into the part).

**The law does not change.** The contact tolerance, the stencil, the leaves and an unread ray keeping the region's reach are as before. A rectangle is only credited once a test the upright prune already trusts holds it; a region proof is a subset of what the exact reads remove.

**Considered and dropped.**
- Skip a stencil ray that spends its budget in `eroded_spans_at`: every ray near the arcs spends it, and the reads became slower, not right.
- Lift the bisection's point a tool radius up the flank: correct, but every arc ray still bisected to `RAY_EPS` at both walls (about 1 ms a ray inside the part) and a contact check took minutes.
- Grow each region's interval by bisection on the rectangle test: right, but 80 us a classify call; the chord on the extreme lines gives the same interval in one step.
- Stop refining once the depth is within a leaf of the bound: not needed once the halves clear the path ends, and it would have changed what the law reports.

**Cost to change later.** The new code is one file (`carry_side_section.rs`) and one branch in `Cut::keep`; `field_arc` exposes the piece's section (`ArcPiece::level_flat`). Dropping the halves only costs time; dropping the region proofs returns contact checks near side-on arcs to leaf-by-leaf reads.
