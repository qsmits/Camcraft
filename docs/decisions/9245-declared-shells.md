## #9245 - Each closed shell of a declared stock is read on its own

**Decided.** The solid layers of a declared stock come from its closed shells, one
shell at a time (`stock_sim::declared_shells`). A shell is the set of facets that
hold together through edges with exactly two facets. The gap of a column is the
highest material of any shell that no layer of the carried stock holds. This
closes the known limit of #9199 for the declared stock.

**Why.** All the surfaces of a column were read as one list. Three shells in a
chain, each of which overlaps the next, read up, up, down, up, down, down. The
list closed the layer at the first underside and opened a new one under it, so a
full block had a hollow. That hollow can be the same as the channel of the carried
stock. Then no gap was found, and a holder went into the declared material with no
finding.

**What cannot be counted is solid.** The safe side is one layer from the highest
to the lowest surface. It is taken for:

- the facets that are in no closed shell: a torn mesh, or facets that do not meet
  at equal corners. They are read together, as one part;
- a column of a closed shell whose surfaces do not go up, down, up, down. This is
  a shell that crosses itself, or a point on the rim of a step.

A part that is not closed can miss its top or its bottom in a column. One rule
says when: the surfaces of the part itself go in at the top, out at the bottom,
and in as often as out. Such a column is solid from the highest to the lowest
surface of the whole declared stock. Each other column that the part meets is
solid through all of the declared stock, because nothing tells where the missing
surface was. Without this rule, a body with no face where it sits in another body
was read with no material. The rule is also read over a convex carried stock,
and a missing top does not lower the gap to the bottom of the block.

**No column reads less than one list gives.** The surfaces of the whole declared
stock are also read as one list, as before this change. Each column keeps the
higher one of the two readings. Where two opposite faces are at one place, the
shells alone can miss material. A model that has each facet in both directions is
an example: a facet and its own copy join into a closed shell with no inside. The
one list shows that material. The rule comes from the counted review of #9277,
which ran ten such models.

**Over a convex carried stock, each column is also read whole.** Where the declared
stock is closed, a column there is material from its highest to its lowest surface,
as before this change. One open facet anywhere in the model started the reading by
shells instead, and the one list can have a hollow that is not there. A small open
scrap far from the cut then took a refusal away. The rule comes from the counted
review of head `2082825d` of #9277. It also refuses a true hollow under the carried
stock, as before.

**Known limits.**

- **Unsafe side, not new: #9293 has this row.** The one list can miss material of a
  model that has each facet in both directions. An example is a two-sided block
  without two of its sides, with closed blocks in it, over a carried stock that is
  not convex. No part of it is open, so its walls are not read.

- A part that is not closed and that has neither a top nor a bottom in a column (a
  box that is open at its two ends) has no surface there to count. #9286 reads the
  walls beside such a column (`9286-declared-walls.md`).
- A model that is not closed is refused more than necessary over its hollows, and
  one that is not closed and inside out through its whole height. It is the safe
  side.
- Closed bodies that share a whole face, and a body that is in the model two times,
  have edges with four facets. They are read as not closed, so a clear hollow
  between them is refused. It is the safe side.
- A closed shell that faces inward (a sealed hollow in a model) is read as solid.

**The same mesh has no gap.** Where the declared facets are the carried facets,
one by one and within 0.00001 mm, nothing is read. Without this, a model with
facets that do not meet at equal corners would be refused over its own hollow.

**Dropped.**

- The highest and the lowest surface of the whole declared stock in each column of
  a part that is not closed. A small closed body in the open one gives the two
  surfaces, and the material on to the missing face is then missed.
- To take out each face that two bodies share, so that the bodies hold together as
  one shell. A shared face can be the only surface that shows the material, for
  example where the outer ends of the bodies are missing. The post was then not
  refused.
- To pair the facets on an edge of a shared face by their angle. Two bodies with
  tops at one height would then hold together as one shell, and their surfaces
  could count as a hollow that is not there.
- One layer for each column of the declared stock, as the issue proposes. It
  refuses a correct job: a setup that declares the same channel as the carried one
  would hold the post. A pin of #9199 has this case.
- One count of all the surfaces of a column. A point on the edge between two
  facets meets the two, and two shells can have a top at the same height. The
  count cannot tell these two cases apart.

**The carried stock is read as before.** A hollow that is not there gives a
refusal that is not necessary, which is the safe side.

**Cost to change later.** Low: one function in `declared_layers` and one small
module.
