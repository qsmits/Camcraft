## #9252 - A model stock with an open mesh is not a full block

**Decided.** The clause of #9217 (`setup_stock_stated`) reads a model stock as a
full block only when its mesh is closed too. The gaps up to 0.001 mm are closed
first (`healed` of #9200), then `winding_of` reads the bodies. Each body must be
closed, with its facets all outward or all inward. The area check of #9217 stays.

**Why.** The area check adds the facets in each side of the bounds. A facet that
is there two times replaces a missing one, and a small hole is less than the
limit of the check. Such a job had no line, and it posted a rapid through the
stated block. A closed mesh that is wholly in the sides of a block covers each
side in full or not at all. So the closed mesh and the areas together prove the
full block, and neither of them does it alone.

**Considered and dropped.**

- `winding_of` without the closed gaps. It reads a block with a T-vertex on an
  edge as open, so it holds the post of a correct mesh. Three rows of a test pin this.
- A smaller limit in the area check. It cannot find a facet that is there two
  times, and rounding makes a correct mesh fail.
- A count of equal facets. It finds row 1 of the issue only, and not a hole.
- To repair the mesh and use it. The stock of the user must not change silently.

**One question.** `fills_its_bounds` asks for the closed mesh itself. So each
caller asks the two, also one that a later change adds.

**Known limits.** A correct block with a gap beside an edge is held. The area
check does this first, from a gap of `area * 2e-6 / edge`: 0.00016 mm on a side of
80 x 80. A gap wider than 0.001 mm is always read as open. The line says that the model is not a plain full block; to repair the mesh, or to use a
box stock, is the way round.

**Cost to change later.** Small: one function and one condition.
