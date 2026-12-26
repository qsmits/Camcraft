## #8952 - A stock that names a body which the operation does not cut

**Decided.** Five rules in `turn_places` (`bodies.rs`, `in_block.rs`, `joint.rs`):

1. **A block left over from another body names no part.** A setup takes the
   carried stock, which is a box, and has a block of its own that is made from a
   body. The block names the part only when that body has a share of the carried
   box: it lies in it, or it stands out of it. Else the carried box is read, and it
   names no part when the document has several bodies.
2. **Each body in the carried box asks when there are two or more.** The block can
   name the wrong one of them. The places go along with the named one, and its move
   asks for a check too (`LOOSE`). The move of another one takes nothing along, and
   asks. A paste asks after a move of the same bodies.
3. **A tagged body whose solid is in a box stock asks**, also when a body with no
   tag lies in that box. A paste reads the same bodies.
4. **The move that takes the named body out of the carried box asks.** The places
   go along with it. The box stays, so from then on rule 1 applies: a later move of
   the body takes nothing along, and asks. A move back does not bring the places
   back; the user checks them, or takes the moves back with undo.
5. **The order of the bodies in one command decides nothing.** A model group moves
   each member with its own edit of the operation. The edits are joined: the places
   of the member that takes them along, and each note that any member adds. One of
   these notes is a refusal that no confirmation clears (`REPICK`, for a hole that
   must be picked again). To join only the question lost it when the refusing member
   was not the first one, and the old hole posted after one confirmation.

In each case the post is held until the user confirms.

**Why.** A Slot went along with a body that it does not cut, and a Drill kept its
old hole when the real part moved. The two posted with no message. In the second
case the part had a tag while it turned. The only body without a tag was then a
small one in the same box, and the box named it.

**What this changes of #8605.** That decision says that nothing asks while a part
without a tag stands in the stock. A second body in the box does not show that it
is what is cut. So the sentence is now true only for a fixture that stands round
the block or against it.

- **The solids decide, not the boxes.** The box of an imported vise holds the block
  between its jaws. Its solid only touches the block, so its move asks nothing.
  The test is the one of the fixture warning (`fixture_clash::clash`), and its
  limit of 0.05 mm. An open mesh has no solid: it asks only when its box lies in
  the box of the block.
- **A tagged body is still never the part.** Its move takes no place on a stock
  along. The rule adds a question, and nothing else.
- **A block made from a tagged body stays unknown**, wherever that body stands.

**Cost.** One confirmation for each operation on the box when a fixture that sinks
into the block moves, or one of several bodies in the carried box. The user confirms
also when the block names the correct one.

**A vise that an import puts into the block.** The import puts it at the zero of its
file, so it can stand in the block, and its first move asks for each operation on
that stock. Nothing in the document tells such a vise from a part that got a tag, as
in the second case of the issue. So the hold stays. Until the user confirms, the
fixture findings give no verdict (`judged: false` with the reason), as for each
operation that waits for a review, and never "clear". A vise that clamps the block
asks nothing.

**A turned setup.** The setup turns the part and no fixture. A body without a tag is
read only as the setup turns it. Its place in the document can still be in a long
box when the part has left that box, and then no question came. A project file can
give one box to several setups. Then the body is read in each of them: it asks when
one of them holds it in the box, and also when it leaves the box in one of them. This
can ask for an operation in a setup where the body did not leave. A tagged body can be
the part, so it is read at its own place and as the setup turns the part. So a
riser that stands clear of the block can ask too. This is the safe side: to read
only its own place can miss a tagged part.

**Dropped.**
- To ask nothing when the named body moves: a Slot on a 20 mm stock went 45 mm along
  with the wrong body, out of the carried stock, and posted.
- To ask for each tagged body whose box meets the block: each move of an imported
  vise would hold each operation on the stock.
- To take the places along again when the named body comes back into the box: a
  leftover block of a different body would then take them along too.
- To read each block on the way of the carry (Setup2 for an operation in Setup3):
  the carried box is read there, and its rules ask for each body in it.

**Not covered.** A fixture with an open mesh that stands out of the block. A body
that comes into the box from outside: its place before the move decides (#8906).

**Cost to change later.** Small: one module, no data in the file.
