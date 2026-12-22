## #6300 - An operation that waits for its picks says so (flow slice 43w)

**Decided.** A ninth state word, "Waiting for picks" (`Word::Waiting`). A
Drill whose tool fits no hole, and a Contour, Pocket, Slot or Circular with an
empty pick list, no longer read "Failed". The row, the band, the Post window,
the Issues row and the pill say the new word in an attention tone (not red).
The Issues fix is the pick button: "Pick holes" for Drill, Bore and Thread
(the Holes row), "Pick geometry" for the others (the Source row). No
"generation failed" toast; the status line says "Drill1 waits for its holes -
pick them on its page". The word is read live: the stored refusal must name
the `Source` row and `operation::waits_for_picks` must still be true.

**Why.** Walk 3, stumbles 1 and 2: a new operation that has nothing to cut
yet is not a failure of the user's, and red told them they had broken
something.

**The post stays held.** The generation door, `OpStatus::Failed` and the post
gate are untouched, so a waiting operation still stops the post (Prime
Directive: an operation is never dropped from the program silently). Other
operations still generate on.

**Dropped.** Letting the post go without the waiting operation: it would
leave a hole in the program with no word to the user. A new `OpStatus`: it
would touch the post gate and every reader of the status. Showing the word
only on the page: the Browser and the Post window would disagree.

**Cost to change.** Low: one word and one helper; `Word::Waiting` is read at
each exhaustive match. Also in this slice: `causes.rs` got its
`BeyondReach` arm on a throwaway commit (the base did not compile).
