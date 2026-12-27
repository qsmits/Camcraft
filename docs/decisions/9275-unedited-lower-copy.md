## #9275 - A stated block over a later stock that is an unedited copy

**Decided.** The clause of #9217 (`setup_stock_stated`, gate kind
`carried_stock`) compares the later own stock on each side when that stock is an
unedited copy. Before, it compared the outline and the bottom only.

- The compare is the one of the clause for the block of Setup1 (`missing`): the
  six sides, the round of a bar, and a model that is not a plain full block.
- A copy with the same facets as the stated block is free. This is the job with
  one stepped blank in each setup.
- For a top that a lower block took away, only the top is compared in addition.
  The outline of that lower block is compared as before. A copy that is a laid
  bar is read by its round there, against the part of the block over the lower
  one.
- With #9264 in the same function, the old copy is asked before the round
  underside of a laid bar and before the model that is not a full block. The job
  is held in each order, but only this line says that the stock is an old copy.
  Where the lower block is a laid bar, the part over it starts at the round
  (`lost_from`), not at the top of its bounds.
- A copy of Setup1 is held also, not only a copy of Setup2 from before the edit.
- A stated lower stock stays free. This makes one dropped point of #9217
  narrower: "to hold a later setup whose block is only lower". It is still
  dropped for a block that the user stated.

**Why.** A lower top is free because it is the user's word, and an unedited copy
is not the user's word (`setup_stock_copy`). The same job was held with "its own
stock" in Setup2, and posted with "from previous". Also, a cut in Setup2 excuses
the copy from the check of #8078, because the simulation carries the real block
past it. Here the simulation does not have that block. The clause reads the
document, so no stamp changes and no path reads Stale.

**Considered and dropped.**

- To compare the two tops by their bounds only. The bounds of a bar or of a
  stepped model hide a part that is not there.
- To change `setup_stock_copy::source_setup`, so that a copy is compared with
  the block that a setup "from previous" states. That does not find the copy of
  Setup1, and it changes the check of the probe height.
- To post for the copy of Setup1. The way out is short: state the stock of the
  later setup, also with the same size.

**Known limits.**

- Setup2 states a taller block and cuts all the additional height away, and
  Setup3 has an unedited copy of Setup1. This job is held. #9217 has the same
  limit for a wider block.
- A copy that is older than an edit of its source can get two lines: the one of
  #8078 and this one. The two are true.

**Cost to change later.** Small: one function in a module of its own.
