# 4753 - link law for Pencil, Corner and Geodesic

Issue: #4753 (P1). The rapid links and the plunges of the 3D locus
strategies were not checked against the model.

## Chosen

One shared law, `crates/motion/src/finishing3d/link.rs` (`LinkLaw`), used by
`pencil.rs` (Pencil and Corner) and `geodesic.rs`.

- A link is three moves: a Z-only lift to the clearance plane, an XY
  traverse on that plane, a Z-only plunge. No rapid changes XY and Z
  together.
- The plunge column at the start of a run and the lift column at its end are
  certified with `support::column_clear`, from the clearance plane to the
  ball center. Pencil and Corner use the currency of `crease::rests`
  (`r - 1e-6 * max(r, 1)`). Geodesic keeps its currency (`r - tolerance`).
- A run whose end has no clear column is trimmed. The end moves inward to
  the first vertex with a clear column, then a bisection on the leg before it
  finds the nearest clear point (24 steps). The found point is itself
  tested, so it is certified and not assumed.
- A run with no clear column at any vertex is not cut. The path has a note
  with the count. If no run is left, the operation is refused with
  `GenError::Empty` and the message names the clear column.

## Why

- The issue offers two fixes: lift first, or check the whole diagonal link.
  The lift needs one column test for each run end, and the plunge needs the
  same test. The traverse is on the clearance plane, and `validate` already
  puts that plane above the model. Thus one test covers the three findings.
- The lift at the end of a run is in the same defect class as the plunge
  (F3): a run that ends below a shelf lifts through the shelf. The issue
  does not list it, but "Done means" asks for the whole class.
- A trim keeps the reachable part of a crease that is covered in part. A
  coarse mesh has long edges, and a refusal of the whole run would leave
  reachable material as rest.

## Dropped

- A check of the diagonal rapid along its length (the second option of the
  issue). It keeps a move that the posts write as one `G0 X Y Z` block, and
  it needs a new swept-segment test for each link.
- A refusal of each run that has one blocked end (no trim). It is safe, but
  it loses the open half of a crease that is covered in part.
- A removal of each interior vertex whose column is blocked. A feed can take
  the ball below a canopy: `crease::shrink` (Pencil, Corner) and `leg_clears`
  (Geodesic) certify those legs. Only the vertical moves need the column.
- A change to the other finishing strategies (rings, raster, flow). They
  have their own link code and the issue does not name them.

## Behaviour change to note

Geodesic refused a piece when the column of its first point was blocked. Now
it trims that end like the other end, and refuses the piece only when no
vertex has a clear column. The note "run entries refused" keeps its text. A
new note counts the trimmed ends.
