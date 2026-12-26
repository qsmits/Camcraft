## #9193 - A V-Carve with a pick on the stock reads the parts that stand in it

**Decided.** A V-Carve with a pick on the stock, for example its top face, is
refused by name when the picked area covers the land of an engraved or a
stepped part in that stock. The rules for the part are those of #9097 and
#9170. The message says that a pick is on the stock, and it names the part.

**Why.** #9170 reads the parts only when the source is the stock. A pick of
the top face of the same stock carved the same finished land with no warning,
and it posted.

**How the picked area is read.** For each part that the carve can reach. With
picks, that is a part whose box in XY meets the box of the picked area, also
when the part stands beside the stock: one pick can be on the stock and one on
that part.

- the area covers land of the part at Top: an engraved or a stepped part is
  refused, and a part with no engraving is carved, as in #9170;
- a flat floor in the area that is under Top and above Bottom is refused, and
  the message says to set Bottom to that floor. The carve would go through a
  finished face: the floor of a pocket, the floor of the engraving itself, or
  the ground round raised letters;
- a sloped or a round face in the area is refused. One case passes: the area
  covers no land of that part at Top, the face is in a hole of that land, and
  the face is steeper than 30 degrees from flat. Such a face is a wall of the
  engraving: 30 degrees is the flank of a V-bit of 120 degrees. A flatter face
  there is a finished floor. Each part is read with its own holes, so one carve
  can hold the picked engravings of two parts.

So the edges of the engraving, and the ground round raised letters, carve.

The area is read 0.005 mm inside its edge. An edge of the pick that lies on an
edge of the part is not an overlap.

**Where.** In `selection_region`, which the preview and the generation both
call. Thus a refused operation draws no outline. The check runs before the
area controls: an area boundary does not lift the refusal, as in #9170.

**Stamp.** The parts are in the stamp of such an operation, with the term of
#9170. A path that was saved before reads Stale one time. A V-Carve with picks
on other entities only keeps its stamp.

**A refusal, not the warning of #9123.** The issue recommends a warning, so
that a pick on the stock and a pick on the part agree. The refusal is taken
for two reasons: the same cut with the stock as the source is refused
(#9170), and the warning of #9123 does not hold the post, so the finished
face can still be cut. The pick on the part stays with #9123.

**Limits.**

- When the area covers land, the whole part is read. A pick that covers only
  land far from the engraving is refused too. The edges of the area to carve,
  picked on the part or on a sketch, are the way out.
- The default Bottom is 2 mm under Top, so a shallow engraving is refused
  until Bottom is at its floor. The message gives the height.
- Land at Top with no engraving in the part is carved down to Bottom, as with
  the stock as the source.
- A wall that a V-bit of more than 120 degrees left is read as a floor, and it
  is refused. A steeper face in a recess is judged with the cone of the tool:
  `9229-vcarve-steep-face.md`.
- Bottom decides what the carve can reach, not the length of the V, as in
  #9170.
- A letter cut through the part leaves a part with no engraving, and its top
  is carved, as in #9097.
- An engraving with its flat floor wound inwards is found only when the area
  covers that floor and Bottom is under it. With Bottom at that floor, or when
  the picks leave it out as an island, it is not: that is the shared rule of
  #9097, and #9200 has the fault.

**Dropped.** A judgement of the cut path against the solid part: it is the
work of the check at the post, and a V-Carve is credited there down to its
Bottom.

**Cost to change.** Small: one function, `vcarve_op::stock::check_picks`.
