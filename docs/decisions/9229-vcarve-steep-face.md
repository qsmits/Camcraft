## #9229 - A V-Carve of a picked recess is refused when the V-bit cuts a steep finished face

**Decided.** A V-Carve with a pick on the stock is refused by name when the
cone of its V-bit cuts a steep face in a picked recess. The message gives the
depth of the cut. Before, #9193 read each face of 30 degrees from flat or
steeper there as a wall of the engraving, and the carve cut up to 1.92 mm into
such a face with no warning.

**How the cut is read.** At a point with the distance `d` from the edge of the
picked area, the carve goes `d / tan(angle / 2)` under Top. It never goes under
Bottom, or deeper than the height of the cone. This is the surface that the
inscribed circles of the V-Carve leave. The path keeps 0.0025 mm of its wall
allowance on each move, and only that part is taken off `d`. A face that stands above it is cut. The greatest cut is searched in the
facets themselves, with no grid of samples: each cut deeper than 0.01 mm is
found, and the depth in the message is within 0.005 mm.

So along a straight edge a wall as steep as the flank of the V-bit, or steeper,
carves. A flatter wall is refused, and also a ridge that stands in the recess.
At a corner of the land the two walls meet in a line that is flatter than each
of them, and the V-bit goes round that corner as a cone. For a corner of 90
degrees and a V-bit of 90 degrees the walls must have 55 degrees or more: with
45 degrees the carve cuts 0.29 mm into that line, and it is refused.

**Beside the area.** The flank goes on over Top: at the distance `e` from the
picked area it is `e / tan(angle / 2)` over Top, out to the radius of the tool.
A part that stands higher there is cut, and it is refused too. This is the row
of the review of #9208: Top in a cell that is 0.2 mm under the land beside it.
Top at the land carves.

**Where.** The rules are `machining2d::cut_into` and `cut_beside`, in the motion
crate. The check of #9193 calls them, so the preview and the generation agree.

**Stamp.** A V-Carve with a pick on the stock reads Stale one time, because a
path that was saved before can have this cut.

**One case of #9193 changes.** An engraving that a V-bit of 120 degrees left
was carved with a V-bit of 90 degrees. It is refused now: the flank of 90
degrees cuts into those walls.

**Limits.**

- A pick on the edges of the part, not of the stock, is not checked. That is
  the case of #9123.
- The chords of a coarse mesh can read as a cut with a sharp V-bit. A round wall
  that the same V-bit left is refused when its chords are about 0.009 mm off the
  round and the V-bit has 30 degrees (0.02 mm deep). With chords of 0.0045 mm it
  carves. To take off more than the path keeps would hide a true cut.
- With flat clearing off, the V-bit leaves the middle of a wide recess. The
  check reads it as cleared, so a ridge there is refused too.
- Beside the area, the V-bit is read as if its tip went along the whole edge. In
  a wide recess the wide part of the cone stays farther in, so a high wall
  between that place and the radius of the tool can be refused with no cut.
- A part that stands over Top inside the picked area is not judged by these
  rules: the user set Top under it.
- The 30 degrees of #9193 stay: a flatter face in the recess is refused as a
  floor, also when a V-bit of more than 120 degrees could follow it.

**Dropped.** To compare the angle of the wall with the angle of the V-bit. It
finds a wall that is too flat, and not a ridge that stands away from the edge.

**Cost to change.** Small: one module, and two calls in `vcarve_stock.rs`.
