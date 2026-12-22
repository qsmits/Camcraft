## #7741 - The stock "As Setup1 leaves it", with its state (flow slice 45)

**Decided.** The Stock group of a later setup has one choice: "As Setup1 leaves
it" or "Its own stock". For the first one it shows the size of what comes in
and its state: "Up to date with Setup1", "Out of date with Setup1" with
"Regenerate", or "Setup1 is not generated yet". The fields of the setup's own
block are not drawn then, because that block is not cut.

"Out of date" is also a review row in Issues, "Setup2: the stock is older than
Setup1.", and its button regenerates the stale operations of Setup1. It holds
no post by itself: the stale operations do.

**A carry that is refused** (another machine, a machine that is no mill, a turn
that is not a quarter turn) is not offered. The page then says "This is the raw
block. The cuts of Setup1 are not in it.", because a user took that block for a
lost carry (#8226). The refusal itself did not change.

**Cost to change later.** Small: words and one reading (`carried_stock`).
