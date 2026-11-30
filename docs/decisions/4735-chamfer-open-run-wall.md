## #4735 - 2D Chamfer refuses an open edge run whose tool body meets a wall

**What was decided.** An open 2D Chamfer run is checked against the tool's
body above the chamfer's top plane. The body is the ideal cone from the
virtual tip (radius `height / tan(angle)`), limited to the tool's radius.
The body is swept along the complete ride (the lateral entry and exit
included) at heights above the top plane, and each sweep is intersected
with the model's section at that height. An overlap refuses the operation
by name, at the place of the overlap. The check is in the motion crate
(`machining2d::chamfer_body`), and the app dispatch gives it the tool's
radius and the heights to read (`ChamferBody::over`).

**Why.** The side read (`material_side`) probes the middle of each edge
only, at two heights below the top plane. It cannot see a wall at the end
of the run, and no check read the model above the top plane. The run
generated with no finding, and only the program gate saw the gouge. The
Prime Directive wants the refusal at generation, by name.

**Heights that are read.** The check has two parts.

- *Sections at sampled heights.* `ChamferBody::over` reads each band
  between two vertex heights above the top plane at its two ends (0.01 mm
  inside) and at its middle, to 96 heights at most. These reads find a
  tool that is inside the model.
- *Facets at each height* (review of PR #4838). Samples alone miss a
  sloped wall that meets the tool between two reads: a wall that leans
  away from the run can be clear at Z10.01, Z15 and Z19.99 and still cut
  at Z12. So `ChamferBody` also keeps each facet that reaches above the
  top plane. Each facet is cut into Z slabs. Over the cone the slabs are
  thin (the radius grows 0.05 mm at most in one slab, 512 slabs at most).
  Above the cone one slab has the full radius. The slab's largest radius
  is held against the distance from the ride to the facet piece. The
  check is conservative: it can refuse up to one slab's radius growth
  early, and it never passes a piece that the tool meets. When no facet
  comes near the tool at any height, the inside or outside state cannot
  change between heights, so the sampled sections and the facets together
  prove clearance.
- *The facet check starts at the top plane* (round 2 of the review). The
  first sample is 0.01 mm above the top plane. A facet check that started
  at that sample missed a thin wall in the strip below it. The facets are
  now read from the top plane up, so no height above the plane is unread.
  For a tool larger than 25.6 mm in radius, the 512-slab cap makes each
  slab grow more than 0.05 mm. The check stays conservative there: it only
  refuses earlier.
- *Dropped: refuse when the samples are too far apart.* The sections give
  no slope. A distance between samples cannot prove clearance.
- *Dropped: the tool at the band's top radius against the union of the
  two end sections.* A section between two heights is not inside the
  union of the end sections in general (a thin tilted wall moves across
  the gap).

**Considered and dropped.**

- *Stop the ride short of the wall, with a note.* The issue permits it.
  It needs a trim of the ride against a clearance set that changes with
  height, and new entry and exit moves at the trimmed ends. A wrong trim
  is a silent wrong cut. The refusal is the same answer that 2D Contour
  gives for an open run that ends at a wall (`clear_of_part`). A later
  issue can add the trim.
- *Call 2D Contour's `clear_of_part`.* It sweeps one radius at the cut
  levels. The chamfer tool is a cone: its radius changes with height, and
  the heights that matter are above the top plane, not at the cut levels.
- *Add the tool's radius to `ChamferParams`, or change the signature of
  `chamfer_open_runs`.* Each changes every caller and test that states the
  law on the face alone. A second door, `chamfer_open_runs_with_body`,
  keeps them unchanged. Only the app calls the second door.
- *Check the body below the top plane too.* There the cone is the chamfer
  itself: it overlaps the model by design. The end caps below the top
  plane stay inside the chamfer's own width, as on a closed loop's corner.
- *Use the shank and holder diameters.* The verify pass has laws for the
  shank and the holder (`ShankHit`, `HolderHit`). This check is for the
  cutting body only, up to the model's top.
- *Name the operation in the program gate's gouge line.* The issue asks
  for it also. The program simulation judges the final stock and keeps no
  record of which operation removed a cell. That is separate work in the
  simulation, filed as a follow-up issue (named in the PR body).

**Cost to change later.** The check is one module with one call site in
each ride branch of `chamfer_open.rs`. A trim in place of the refusal
replaces the two calls. Closed chamfer loops (`chamfer_with_tolerance`)
do not use the check: a closed loop has no run end, but a wall that stands
within the tool's reach of a loop is not read here either.

**Clip vertices (review round 3).** `cut` drops consecutive duplicate
vertices within the graze tolerance. It also removes a duplicate at the
closing edge. `inside` skips zero-length projected edges. A facet vertex on the clip plane can otherwise appear twice.
The resulting zero-length edge makes the inside test report clear for a
ride deep inside the facet piece.

**Considered and dropped for the clip.** Removing duplicates alone leaves
`inside` open to degenerate edges from other inputs. Skipping degenerate
edges alone keeps duplicate vertices in each clipped piece. Both checks
keep the clip and the distance test consistent. Changing the graze
tolerance later requires the clip and inside pins to run again.
