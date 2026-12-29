## #8387 - "Seat on the stock" takes along what the vise stands on

**What was decided.** One command seats a vise and leaves no new gap under it,
or says why a gap is left. Point 1 of the issue only.

1. **Which fixtures go along.** All that the vise rests on with a level face or is
   bolted to, down to the lowest fixture, and all that stands on those. They
   move as one, or none of them moves.
2. **A bolted vise keeps its hole.** Its plate goes the whole way of the vise,
   also sideways when the jaws close on milled sides. Under a vise that only
   stands on the plate, the plate changes its height only.
3. **When only the jaws close**, a plate that the vise only stands on stays. A
   plate that the vise is bolted to goes sideways with it (item 2). When that
   plate must stay (items 4 and 5), the vise leaves its hole, as before.
4. **What holds or touches the stock stays, and the stack with it.** This is
   judged by the boxes. A clamp on the part, a stop at its side and a second
   vise with the part all stand right where they are.
5. **A stack also stays** when a fixture of another setup is bolted to it, when
   it would come into another fixture, when the lift is more than the limit
   of the carriers (what was cut off under the part, and always 10 mm), and
   when the contacts are too many to read.
6. **Down only over a table that the machine states**, and not below it.
   Without the stack, the vise would come into its plate, and the clash check
   refuses that by name as before. The refusal now also says why the stack stays.
7. **When the stack stays, the vise is seated alone, as before.** The status line
   and MCP (`left_behind`) give the reason and what the step leaves (item 10).
   The stack check (#8329) holds the post for a gap as before.
8. **One undo step.** `moved` names each fixture that changed.
9. **A second vise with nothing in it.** The seat check already lifts a spare vise
   that stands at the same height. On the same stack as the seated vise, bolted or
   only standing, it now goes the whole way of the stack, also sideways, and keeps
   its hole. On another plate that shares nothing with the first stack, that plate
   goes up with it and never sideways. Each stack goes or stays by itself: one that
   must stay does not keep the others back. A spare vise at the stock stops a
   stack that goes sideways.
10. **What is said.** Each gap that is new, has another size, or is over another
   fixture; each fixture that is no longer bolted to its plate; each vise that no
   longer stands on its fixture; and each fixture that stood on the table that the
   machine states and then stands over it, with the distance. These are words
   only. The new words on the table and the bolts hold nothing.

**Why.** The vise and its plate are one thing on the machine. To move only the
vise made a model that the post then held, and the user had to do the
same move again by hand.

**Considered and dropped.** To refuse the whole command when the stack cannot go
along: the vise could be seated before, so this would take a step away. To move
only the plate and leave the other fixtures on it: that moves the gap to those.
To go down without a table: nothing in the document shows what is there. To stretch
the plate to close the gap: the user knows its real thickness.
To keep a spare vise in place when its plate goes sideways: it would leave its hole.
To hold the post for a stack over the table: no check did so before, and a parallel
or a riser that is not in the model is common there.

**Not covered.** A chuck, and a plate with its mod vise, on top of other steel.
A vise that CamCraft itself keeps at a changed stock. A contact that is no
level face, as a dovetail: such a base stays, and the gap is said.

**Cost to change later.** Small. The rule is in `commands/seat_supports.rs`, the
words in `commands/seat_left.rs`; the contacts come from `fixture_stack/rests.rs`. No file format changed.
