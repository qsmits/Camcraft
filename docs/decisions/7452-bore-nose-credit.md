## #7452 - A boring bar in an axial cycle is credited to its programmed bottom only

**Decided.** `rest::credit::of` credits a boring bar (`ToolKind::Bore`) in a
Drill or Bore operation with its full radius down to the programmed bottom.
The floor is rounded by the nose radius at the wall: `Credit::corner`, clamped
to the bar's radius, read as the corner of a bull nose atom. The nose centre
path (`Ahead::nose`) stays for a turning operation only (`cutting_turn::css_op`),
where the bar rides above the cut. A nose of 0 gives the square floor as before.
> **Follow-up decision.** Keep the full nose radius when it exceeds the bar radius, and lift each column to the clipped circular profile because the required lift varies across the bore. For nose 6 mm, bar radius 4 mm and bottom Z19, the axis changes from Z19.0 to Z19.343. The hemisphere and smaller nose profiles are preserved in `a_through_bore_and_a_large_nose_against_a_shallow_bore`.

| Case (D8 bar, bottom Z16, nose 2) | Before | After |
|---|---|---|
| Credited floor at the axis | Z14 (2 mm below the programmed bottom: the path of the nose centre was lowered to the tip and swept as a ball of the nose radius) | Z16 |
| Credited floor at 3.9 mm from the axis | Z20 (the ball reaches only 2 mm from the axis) | Z17.4 (the nose arc rises to the wall) |
| D1 drill with R plane Z15 after a D6 drill and the bar, both to Z16 | accepted: rapid in stock 1 mm | refused, as with nose 0 |

**Why.**

- An axial cycle already records its cutting bottom. Lowering by the nose adds a
  cut that did not happen.
- A rounded floor stands higher than a flat one near the wall. The corner keeps
  that material standing: too little credit is an air cut or a refusal, too
  much is a rapid into stock.
- Dropped: no credit at all for the bar (safe, but the bore widening then stays
  as stock for later operations). Dropped: a flat disc (too deep at the wall).

**Other readers and tools.** The turning readers (`turning_feeds`,
`turning_holder`, `turning_rapids`, `g76_start`, `pilots`) read `Ahead::nose` and
now see it only in a turning operation; an axial bar has no turning reader.
The setup sheet and the stock simulation do not read the credit. The stock
simulation cuts an axial bar as a flat disc (over-removal, the safe side of a
gouge verdict). The insert (`Turning`) keeps its nose in a turning operation.
Other tools with a corner radius (bull nose, groove, form) were not changed here:
the bull nose already passes `corner` to the atom; the others are turning tools
read through `Ahead::nose`/`band`.

**Stamp.** The rest digest hashes `corner` (tag 2) in place of `nose` (tag 3)
for an axial bar with a nose. Only a later operation after such a bar goes
stale; every other saved operation keeps its stamp.

**Not covered.** A tilted axis: the column engine refuses a posed predecessor
(`refuse_unjudged`), so the rest is unknown, never credited. Inch: tools are
stored in mm; units convert only at display.
