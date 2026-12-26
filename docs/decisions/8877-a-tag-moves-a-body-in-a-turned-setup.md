## #8877 - A tag moves a body in a turned setup, and a turn moves no fixture

**Decided.** An alignment of a setup turns a part and no fixture
(`setup_align::pose_in`). The places of an operation now follow the same rule.

- **A turn of the setup** leaves the places on a body with a tag where they are.
  Where an operation can cut bodies of the two kinds, its places go along as
  before, and the user is asked (`LOOSE`).
- **A tag or an untag** moves the body in a setup that holds the part turned. The
  places of an operation on that body go along, in the same undo step, and the
  user is asked. What cannot go along is refused by name, as for a move.
- An operation on the stock, or with picks on several bodies, keeps its places
  and asks: nothing says that they go with the one body.
- **A paste and a change of the setup** read a body with a tag without the turn.
  A paste asks when the tag changed since the copy and one of the two setups is
  turned. An operation on the stock reads each body that it can cut: with only
  fixtures its places stay, and with bodies of the two kinds they go along and
  the user is asked, as at a turn of the setup.
- In a setup that holds the part as modelled a tag moves nothing and asks
  nothing.

**Why.** The body moved and the places did not, or the places moved and the body
did not. The program was posted beside the body with no message.

**An untag asks more than a move of the same body.** While a part without a tag
lies in the block, a move of a tagged body asks nothing (#8605). Its untag asks,
where the body has a share of the block: the operation can have been made for it
before it had the tag, and the user can have confirmed the tag. A paste asks
after such an untag too. A block made from a model names its part, so it asks
nothing.

**The carried block is read as each setup holds it.** A setup can take the block
of the setup before it and hold it turned. The block turns with the part, and a
fixture does not. So a jaw can be in the block in the second setup only. The
untag and the paste read the block in its own setup and in each setup that takes
it. An operation in a different turned setup on that block can ask too: it is on
the safe side.

**The block can turn while the fixture stands still.** An operation on the stock
of a fixture keeps its places at a turn, a paste and a change of the setup. Where
its setup takes the block of the setup before it, that block turns with the part.
The places cannot fit the fixture and the block, and nothing says which one is
meant. So they stay, and the user is asked (`turn_places/block.rs`). A turn of the
setup that has the block asks for the operations of the setups that take it. A
setup with its own stock, and a linked setup that turns along, ask nothing.

**A link says which block a setup cuts.** A setup that is linked to the setup
before it takes the block from there, also when the two hold the part alike. So a
link or an unlink can turn the block, with no turn of the setup. The question is
answered with the new link, and not with the one in the world. A turn or a link
can also give a setup another block that stands as before. Where the operation can
cut a fixture, this asks too. An equal block at the same place is the same one.

**The delete of a setup asks the same question.** The setup after it then stands
behind another setup, or is the first, and can take another block. It is not
refused, as a new order of the setups is (`ReorderSetup`): the delete of an empty
setup was always accepted, and the check of the places is what the user must do.

**A clamp asks nothing.** The user gives a tag to a clamp in most documents. So
the tag of a body that no operation names, and that has no share of a stock with
a part in it, asks nothing. A body that stands out of the stock has a share: the
rule of #8906 (`unnamed_stocks`) answers it, for a tag as for a move. A question at each clamp would be confirmed unread.

**A block can name the wrong body (#8952).** A setup can take a box with several
bodies in it, while its own block names one of them. The move of each of these
bodies asks, and a tag moves a body in a turned setup. So a tag or an untag of each
of them asks too, and a paste after it (`bodies::cuts_unnamed`, `Lay::moved`).
Where a body lies has one answer for the move and for the tag (`in_block.rs`).

A turn reads the bodies in that box too (`bodies::in_carried_box`). The block of the
setup can be made from a body that is a fixture now, while the part is in the box.
Then the places go along with the part and the user is asked. Without this the
places stayed, with no note, and the program was posted. A paste or a change of the
setup asks when the part of that box cannot be cut in the new setup (`Lay::differs`):
the places can turn on the way, and the operation cuts another body there.

**A soft jaw asks one time.** Its solid has a share of the block, so its tag in a
turned setup asks for each operation on that block. Nothing in the document says
that it is not the part, and its move asks for the same reason (#8906).

**The folders.** A tag marks the pattern folders of the turned setups with a
member that the tag moves, and not each folder as a turn of the body does, for
the same reason.

**An import as a fixture over a model** gives the tag and new geometry in one
step, and the update writes picks of its own. Two writers of one operation in one
step can lose a value. So it is refused by name when an operation cuts the model
in a turned setup: the user marks the model first, then imports it again.

**Dropped.**
- To refuse the tag in a turned setup: a soft jaw is cut in one setup and holds
  the part in the next.
- To hold the post with no carry: the move of the body is known exactly.

**Not covered.**
- An operation that is on the clipboard while its body gets the tag asks for its
  places at the paste. Its folder does not ask for the direction of the copies.
- A file of an older version in which the places are already beside the body.
- A new stock source for a setup or a new stock can put a different block under
  the operation. These commands ask nothing, as before. A new order of the setups
  cannot: `ReorderSetup` refuses a move that changes which block a setup takes.
- A turn, a link or a delete that gives a setup another block, while the operation
  can cut only parts before it. It asks nothing, as before.
- A tilted plane is a place of the document and stays. An operation with one is
  refused in a turned setup. In a setup as modelled, the carried block can turn
  under it: that asks nothing.
- A DXF profile lies on the own stock of its setup. The carried block can turn
  under it: that asks nothing.

**Cost to change later.** Small: one file (`turn_places/tag.rs`) and one lookup
(`tag::turn_of`).
