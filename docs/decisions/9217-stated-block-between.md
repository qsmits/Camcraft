## #9217 - A stated own stock that is larger than the stock that is there

**Decided.** The post is held by name (`setup_stock_stated`, gate kind
`carried_stock`) when all of these are true:

- The program enters a setup by a clip: its own stock, in the same hold.
- The user stated that stock, and it stands past the uncut block on which the
  simulation started, or over a lower block that clipped the stock before it.
- A later setup of the program stands on a stock that does not cover the stated
  block: its outline is smaller seen from +Z, or its bottom is over a part of
  the lost material. That stock is its own, or the one on which its carry
  starts. For a top that a lower block took away, it is sufficient to cover the
  outline of that lower block, from its top.

The line names the setups, the length and the side, and three corrections.

A model stock counts as a full block only when each facet lies in a side of its
bounds, and the facets cover each side one time. Each other model holds the post.

**Why.** A clip only takes material away, so the additional material is in no
later setup, and the program posted a rapid into it. Two statements of the
document do not agree, and the document does not say which one is wrong. The
clause reads the document, so no stamp changes and no path reads Stale.

**Considered and dropped.**

- To add the material in the simulation. The column grid has the size of the
  first block, and a clip can only lower a column. The grid must get wider.
  That is larger work, and it changes the verdict of each such job.
- To compare with the simulated stock. A Face in Setup1 and the same block in
  Setup2 is a usual job, and that comparison holds it.
- To hold a later setup whose block is only lower than the stated block. The
  own stock of a setup ends the material over it, as the clip does.
- To hold a setup that takes what Setup2 leaves. Its paths are judged on the
  whole block of Setup2. A test pins that such a rapid is refused.
- To prove a full model by its volume, with or without an upper limit. Bodies
  that overlap count two times, so the sum can be exactly the full block while a
  gap is open.
- To hold for the bottom only where the stated block goes under the block of
  Setup1 too. The lost material beside that block, or over it, is in the
  simulation at no height, so a later stock can start over it.
- To stack on #9177. The two clauses read different setups and share only
  `setup_stock_copy::missing`.

**Known limits.**

- Setup1 cuts its block down, and Setup2 states the uncut block again. That
  block is not larger than the uncut one, so nothing is held, and the
  simulation has the cut stock there.
- A program in which Setup2 cuts all its additional material away is held.
- A block inside the solid part of a model stock is held when that model does
  not fill its bounds. A full block of several bodies that touch is held too.
- A stated block that is only higher than Setup1 is held when a later stock
  starts over its bottom, also when that start is inside the block of Setup1.
- A setup with no operation, before the first setup that cuts, is not read,
  unless that setup takes its stock "from previous" through it.

**Cost to change later.** Small: one module and one line in the post gate. If
the simulation adds the material one day, the clause goes away.

## #9239 - A block that a setup states over the stock that it takes from previous

**Decided.** The clause of #9217 (`setup_stock_stated`, gate kind
`carried_stock`) also reads the block of a setup that takes its stock "from
previous", when the user stated that block.

- Each such setup is read, also one with no operation that the route of the
  simulation leaves out, and one before the setup in which the program starts.
- A lost block is not compared with the setup that states it, and not with a
  setup before it. Those are the setup itself and a later setup whose carry goes
  through it. The clause of #9140 reads that carry.
- The line says that the setup takes the stock "from previous" and states a
  block too. The three corrections stay.
- A carry can turn the part. When the part is turned after a low block clipped
  the stock, the later stock must cover the whole stated block. To cover the
  outline of the low block is not sufficient then: the lost top can stand beside
  that block or under it.

**Why.** A carry adds no material, as a clip adds none. So the stated block is in
no later setup, and the program posted a rapid through it. The clause reads the
document, so no stamp changes and no path reads Stale.

**Considered and dropped.**

- To read only the setups of the route. The route leaves out a setup with no
  operation when the one step gives the same stock, and that is the first row of
  the issue.
- To change the route. The simulation uses it, so stamps and verdicts of other
  documents can change.
- To put the rule in the clause of #9140. That clause walks back from a setup
  that takes its stock "from previous". Here the later setup has its own stock.

**Known limits.** Those of #9217, for a carried setup too.

**Cost to change later.** Small: the same module.
