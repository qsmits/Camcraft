# docs/decisions - 8903

## #8903 - After a tilted cut, a Face is judged against the stock of the upright cuts

**What was decided.**

1. When the stock that the earlier setups left cannot be read because of a
   tilted cut, the program reads it again without each operation that makes a
   tilted cut. A Face with its Cut Z under the bottom of that stock is refused
   by name. This replaces the second part of item 2 of
   `8825-face-floor-and-sweep.md`, which used the uncut block.
2. The note on the path stays, with a new text: the tilted cuts can have made
   the real bottom higher.
3. When the earlier setups left nothing thicker than 0.02 mm, the uncut block
   judges, and a note on the path says that no stock is left. Before, nothing
   was said.
4. The refusal of a tilted Face states Cut Z and the stock bottom as the field
   states them. Before, the height of the tilt origin was missing in the two
   numbers.
5. Only a Face reads this stock. The fixture check and the rest checks do not:
   for them, too much stock is not always the safe side.
6. The caches of a Face on the stock of an earlier setup read Stale one time.

**Why.** A cut only takes stock away. So the stock of the upright cuts holds the
real stock, and its bottom is never above the real one. No legal Face is
refused.

**What was considered and dropped.**
- *Refuse each Face when nothing is left* - dropped: a film can be real stock
  that the user wants to remove, and a Face above it cuts only air.
- *Leave out only the tilted moves of an operation* - dropped: the whole
  operation is simpler, and it leaves more stock, which is the safe side.
- *Cut the tilted moves with the field engine* - dropped: that changes the
  engine that carries the stock, for each reader.

**What it would cost to change later.** Small. The rule is in
`crates/app/src/operation/face_job.rs` and `crates/app/src/rest/upright.rs`. A
change of the result needs a new stamp salt.
