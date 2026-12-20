## #4558 - Path kernel law suite: L7 compares the emitted moves

**What was decided.**
- The cut gap of L7 (`seq_gap`, and the new `cut_gap`, in
  `crates/pathkernel/tests/laws/kit_geo.rs`) compares what the emitter
  makes of a cut: the closed flag, the exact circle (centre and radius),
  and the polyline with its closing move, point by point with the depth.
  A closed flag or a circle that is in one cut and not in the other is an
  infinite gap. A circle that moved is read as the larger of the centre
  distance and the radius difference.
- The record files of L7 can hold the circle of a cut: an optional word
  `arc=cx,cy,r` after the closed flag. The recorded cuts do not change.
  The format comment names the optional word.
- The entry walk of the grid (`grid.rs`, read by L5) gives each descent
  point its own plane travel (`descent_travel`). A point that the descent
  reaches by a vertical move travels 0. Each other point travels the plane
  length of its run of moves between two vertical moves.

**Why.** The old gap compared point counts and coordinates only. An opened
triangle keeps its points but loses the closing move, and a cut that loses
its circle is emitted as chords on the same points. Both held at 0. The old
walk gave every descent point the travel of the whole descent, so a descent
that moved in the air and then plunged into material read as a ramp.

**Considered and dropped.**
- A Hausdorff gap of the swept polylines in place of the point-by-point
  gap: it is free of order and direction, and L7 must see a reversed ring.
- Travel as the length of the one move into each point: a fine helix has
  moves shorter than one grid cell and would read as a plunge.
- Comparing the family and the helix lead: the emitter does not read the
  family, and no record holds a lead today.

**Cost to change later.** Test code only. A record with circles needs the
`arc=` word; a new gap rule changes only `cut_gap`.
