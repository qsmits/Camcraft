## #4762 - Wire EDM taper: the start hole and the lead are judged on every section, not only on the top plane

**What was decided.** A tapered Wire Contour now judges its start hole and
its lead on the programmed lower plane and on seven sections between that
plane and the top plane (`crates/motion/src/wire_edm/taper/planes.rs`). On
each section the wire path is the linear section of the ruled surface that
the poses of the moves state. Two laws run there:

- The start hole stands on the waste side of the path: inside it for a die,
  outside it for a punch.
- The lead from the start hole to the first point of the path crosses no
  other side of the path. A touch counts as a crossing.

Each law refuses by name, with the start hole, the plane and the side. The
programmed plane is judged first, so the refusal names it when the cut
breaks there.

**Why.** The laws of the vertical cut ran only on the top-plane path (the
kerf scaled by `1 / cos(angle)`). A start hole 0.229 mm inside the lower
section of a 3 degree punch passed, and the wire would burn the punch there.
That is a gouge that passes silently (Prime Directive).

**Why the wire path, and not a rebuilt lower section.** The lower path
stands the kerf offset off the product by construction. Its waste side is
thus clear by that offset, and no lower profile is needed. The laws read
only the lower points and the poses of the moves, so one function serves
the mitre rule and the cone rule. A rebuilt lower section was dropped: under
the cone rule the lower corner is what the rule cuts, so there is no
independent lower profile to compare with.

**Why eight sections.** For nested sections the two end planes decide the
start hole. Sections that are not nested can pass over the start hole only
between the planes, and the test `a_section_between_the_planes_is_judged`
pins that case. An exact swept test (the lead and each side move linearly
with the depth, a bilinear root for each pair) was dropped: it is more code
than the defect needs. The cost is `8 x n` segment tests for a path of `n`
moves.

**Dropped, filed as the follow-up #4794.** The path's own kerf on the lower plane is
not judged here. A punch whose 0.8 mm neck is narrowed 3 degrees over 12 mm
has its two lower sides crossed (Y+0.064 and Y-0.064, swapped), and the cut
is accepted when the start hole stands away from the neck. "The lower ring
is simple" is the correct law for the mitre rule. Under the cone rule a
narrowing corner makes a small loop that is harmless on one side and a
gouge on the other, so that law needs its own design. #4794 has the
reproduction.

**Layout.** The module is `taper/planes.rs`, declared in `taper.rs`.
`wire_edm/mod.rs` is already past 400 lines and does not grow.

**Cost to change later.** The laws are one private function with one call
in `wire_contour_tapered`. A stricter law (the follow-up) adds to the same
module and removes nothing.
