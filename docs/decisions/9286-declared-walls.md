## #9286 - The walls of an open declared model tell a missing top and bottom

**Decided.** In a declared stock that is not closed, each column is also read by
the walls beside it (`stock_sim::declared_walls`). A level line goes from the
column to X-, X+, Y- and Y+. Where it crosses the walls of the open part out of
the material and into it a different number of times, at any height over the
highest or under the lowest surface of the column, a surface is missing. The
column is then solid through the whole height of the declared stock. This is the
rule of #9245 for a column that cannot be counted.

**Why.** A box that is open at its top and at its bottom has no surface in its
columns. The rule of #9245 reads surfaces only, so the box read as empty. A holder
went into the declared material with no finding, and the program posted.

**A bore stays air.** From the bore of a closed body, each level line goes into the
material as often as out of it. This does not need facets that meet at equal
corners. So a model from a file with unequal corners keeps its true holes.

**All heights are read, not samples.** The mesh is cut by an upright plane through
the column. Each line of the cut adds one from its start up and takes one from its
end up. The lines of a closed body cancel. What stays is the hole.

**An opening is more than 0.01 mm high.** The numbers of an STL file are short. A
corner in the middle of an edge is then not on that edge, and in a bore with a
draft the walls beside it do not cancel over a small height. Without this limit,
the rows of the grid at such corners read as solid across the bore. The height is
that of the whole opening, not of its parts between two corners.

**One of the four sides is enough.** A model can miss a wall too. If two sides had
to agree, a body with one wall left would read as air. That is the unsafe side.

**Known limits.**

- **Unsafe side, open: #9293.** Two bodies overlap, each is open at its top and at
  its bottom, and one of them is inside out. Their walls cancel in the overlap, as
  those of a bore do, so the overlap reads as air. No count of walls can divide the
  two cases.
- **Unsafe side, open: #9293 has this row too.** A model that is open at its top
  and its bottom and has each facet in both directions. Each facet and its copy
  are a closed shell with no inside, and their walls cancel. No column has a
  surface, so the one list of #9245 does not show the material.
- On a bore with a very small draft, or in a very large model, that noise can be
  higher than 0.01 mm. Some rows of the bore then read as solid. It is the safe
  side. Where it starts was not measured; a draft of 0.05 mm in 30 mm on a bore
  of 8 mm reads as air.
- Air in line with a missing wall reads as material. One missing facet in the wall
  of a block makes the columns that look out through it solid, also in a true bore
  or beside the block. The post is then refused more than necessary. It is the safe
  side, and the user can declare a model that is closed.
- An opening that is narrower than a grid cell can be missed, as in each grid of
  `declared_gaps`.
- The carried stock is read as before.

**Dropped.**

- To fill each column inside the rim of a missing face. It also fills the true
  holes of a model whose facets do not meet at equal corners.
- To refuse a declared model that is not closed when the stock is set. It changes
  what a user can declare, and a model with one bad facet far from the cut would
  stop the job.
- Level lines at some sample heights. A short wall between two samples is missed.

**Cost.** A model of 482,400 facets with unequal corners, on 801 by 801 columns, in
a debug build: 0.6 s for the walls, of 3.9 s for the whole reading.

**Cost to change later.** Low: one small module with one caller.
