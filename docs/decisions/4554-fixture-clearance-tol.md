## #4554 - Fixture clearance does not depend on a tolerance growth

**Decided.**
- The row guide grows its clip area by a quarter of the tolerance as
  before, then removes the keep-out grown by the tool radius again. A row
  end is never nearer to a fixture than the tool radius.
- The exact circle rings and the helix guide test containment against
  the centre grown by `tol + ARC_SAG`. That area now also removes the
  keep-out grown by the tool radius. One helper of the guide stage
  (`cover::grown_center`) gives the grown area to the rows, the rings and
  the helix, so the three cannot drift apart.
- The legal room of the entry and link stages grows by `ROOM_TOL` first,
  then removes the keep-out grown by the tool radius. Before, the growth
  came last and took the room 5 um into the keep-out band.
- The region builder labels a loop of an Outside centre as a stock edge
  only when each side is on the stock outline: each vertex and the middle
  of each side. A loop with one inner side (a piece that a keep-out strip
  cuts off) is a part wall as a whole.

**Why.** A fixture is a hard keep-out: the clearance must be the tool
radius exactly, and a tolerance is for the approximation of the area, not
for the fixture. A loop label is one value for the whole loop, so a loop
with a wall side must be a wall: a wall is the safe label (no lead or air
entry comes through it).

**Dropped.**
- A label for each side of a loop. That changes `PlanarRegion` and every
  reader of `stock_edge()`; the issue asks only that the inner sides are
  walls. Cost of a later change: a new edge type in `region.rs`.
- Growing the keep-out by the radius plus the tolerance in the region
  builder. That moves the centre away from each fixture by the tolerance
  and changes all cut geometry next to a fixture.

**Effect.** A lead or link that runs exactly on the centre boundary next to
a fixture is now on the room boundary. `holds_path` accepts it within its
touch length; a longer stretch is refused, and the stage takes its next
entry kind or a retract.
