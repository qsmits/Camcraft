## #9264 - A block that is stated again after a laid round bar

**Decided.** The clause of #9217 (`setup_stock_stated`) reads a laid bar by its
round section, not by the top or the bottom of its bounds.

- **The bar is the lower stock.** The space under the round top, inside the
  outline of the bar, is convex. So the facets of the stated block are cut at
  that outline, and the block is lost where a corner is more than 0.001 mm
  farther from the axis than the radius, over the axis.
- **Where the lost part starts.** At the lowest height of the round top that the
  block reaches inside the outline, but not under the bottom of the block. A
  later stock that starts over it holds the post.
- **The bar is the later stock.** The same test upside down, for the part of the
  block that is lost: the material under the round underside is in no check.
- **The later stock is a model** (row L5 of uma-mk on the issue). Its outline can
  have a notch, and the bounds do not show it. A model that is not proved to be a
  plain full block holds the post, as the stock that the simulation started on.
  It does not when it is the stated model itself at the same place: a cast blank
  that each setup states is a usual job.
- **No hold of #9217 ends.** Where the round finds nothing, the bounds of the bar
  are compared too, as before. So a body that is only beside a turned bar, but
  inside its bounds, is still held. The coordinator asked for this.

The geometry is in `camcraft-sim` (`LaidBar`), beside the clip that it
describes. The module of the document only gives it the two ends of the axis.

**Why.** The clip lowers the stock to the round top, so the shoulders at the
sides go away. The clause compared the highest points only, and the program
posted a rapid through a shoulder.

**Considered and dropped.**

- To use the height of the axis as the top of the bar. It is shorter and safe,
  but it holds correct jobs: the same bar that is stated again, and a narrow
  block inside the round. The reading of m3-tbacon on the issue has the table.
- To compare heights. Near the side of the bar the round is vertical, so a strip
  of 0.001 mm has a height of 0.14 mm on a bar of 20 mm. The distance from the
  axis does not have that problem.
- To compare the two column grids. A grid is sampled, so a small shoulder
  between two columns is not seen.
- To hold after a model stock as the lower stock. The simulation refuses to clip
  to a later model stock, so no material goes away. A test pins that the rapid
  is refused.
- To compare the outline of a later model by columns, as `rest::stands_past`
  does. It is sampled too, so a narrow notch is not seen.

**Known limits.**

- A later model whose outline covers the block, but whose top is not flat, is
  held too. That is the safe side. The remedy is a box as the stock.
- A block that touches the bar within 0.001 mm of the edge of its outline is read
  as beside it.
- A stated model with a low part beside a high one can be held under a later bar
  when only its low part is under the round. That is the safe side.
- A standing bar as the lower stock is still read by the square round its
  outline. That holds more than is necessary, and never less.
- Those of #9217.

**Cost to change later.** Small: one module of plain geometry and two calls.
