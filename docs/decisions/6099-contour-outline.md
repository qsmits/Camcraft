## #6099 - A 2D Contour takes closed outlines

**Decided.** A new 2D Contour in a document with one part starts with the
outside outline of that part as ordinary edge picks. The outline is a closed
level rim that is equal to the planar union of all facets of the part. A
part without such a rim keeps the stock as its source. A click on an upright
wall takes the rim below the point of the click. Select all takes the rims
of one level for all parts.

**Why.** Picks are in each file already, so an older build reads the same
cut. Nothing new is stored and the file number does not move. The planar
union proves the outside: one face or a sample of sections can miss a wider
step.

**Bottom and Top.** The pick sets Bottom to the rim only when Bottom still
is the bottom of the model. A Bottom that the user set stays. Top is not
changed: a Top at the wall can stand below the stock that is still there.

**Dropped.** A stored choice "outside only" for a whole model: an older
build does not know it and would cut each hole too. A height that follows
the picked wall: an older build cannot read it. A bridge over a gap in a
rim: it can put the cut on the wrong side of the part.

**Cost to change later.** The rule acts when an operation is created or a
pick is made. Saved operations need no conversion.
