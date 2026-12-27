## #788, #7910 - The part turns in the vise, and the stock goes up on parallels

**Decided.**

- **The vise stands, the part turns.** The Stock group has "Part turned" (0, 90, 180 or 270 degrees) and "Turn over"
  (about X or Y). They work before any vise is there. The part turns about its middle from where it lies, and the
  stock that follows it turns with it.
- **One command, one undo step** (`TurnInVise`): the turn, and each built-in vise that holds the stock closed on it
  again. A vise keeps its own turn and its height under the stock, and goes along its jaws with the middle of the stock.
  The parallels in it keep their height, because they are real bars; only their gap changes.
- **The user sees what changed.** The status line and the row of the vise give the old and the new jaw opening, the height
  of the parallels with their old and new gap, and how far the stock stands over the jaws. The line on the row stays until
  the next step or an undo.
- **A typed opening is not written over.** When the jaws are not at the width of the stock, the turn is refused with both
  numbers: open them to the stock first.
- **Refused by name when it cannot be right**, and then nothing moves: a tilted vise, a vise that does not touch the
  stock now, a vise on the grid of a plate, a turned stock that is wider than the vise opens, a part that would lie at
  another height or tip, and steel in the vise that does not turn with the part.
- **Other fixtures stay and are named** in the status line and by MCP (`not_moved`). An imported fixture has no seat that
  the document knows. A stock that waits for an operation of an earlier setup is not known: the part turns, the vise
  stays, and the seat check says so.
- **The other turn rows and MCP `turn_part` do not change.** They turn the part only. `turn_part` has `in_vise` for the
  new command.
- **"Above the jaws"** on the row of a vise is how far the stock stands over its jaws. A typed height puts a pair of
  parallels under the stock, or changes the pair in this vise, and the vise goes down (`RaiseInVise`, MCP: `set_vise`
  with `above`). The stock, the work zero and the operations do not move. The height that the vise floor gives takes the
  pair out.
- **A small grip is normal.** Jaws with a step or with stamped teeth hold a few millimetres. No check asks for more.
  A vise with a grip step shows its height, and takes no parallels.
- **A vise that CamCraft placed goes with a changed stock** (`StockInVise`), in the undo step of the stock, when the
  stock is changed on the setup page. So a program can post, or be held, where it was not before: the vise closes on the
  new stock. A document that names no setup does the same.
- **Who placed it is read, not marked.** Each placement by the program (the fit of a new vise, "Put the part in the vise",
  parallels under the stock, a turn, a follow) writes down what stands then (`fitted` in the file, `vise_print::Fit`): the
  place, the sizes and the very mesh of the vise and of what is between its jaws, and the surface of the stock. The vise
  goes along only while all of it is so, number for number. Any other change makes it a placement of the user, whoever
  made it (the place form, a locate, a typed opening, an import over it, moved parallels, MCP, a script), and no door
  has to know that. An undo of the change gives the placement back. A file from before has no record: its vises stay.
- **The stock is never refused for a vise.** A vise that cannot hold the new stock stays, the status line says why, and
  the seat check of #8378 holds the post. MCP `set_stock` and scripts move no fixture.
- **A step is tried out on a twin of the document first** (`document_copy::twin`, `commands/rehearsal.rs`), and judged
  there as a whole setup: no two fixtures in one space that were not so before, and the seat check has nothing against a
  vise that moved. A refused step leaves the document as it was, the count of the stock included. The step names each
  fixture that it moves.
- **What holds the part is what the seat check says** (`seat_check::facts`). A vise with nothing in it takes no part in a
  turn. Two vises that hold one part are judged together. The page has a good word on a hold ("Closed on the stock",
  "Grip depth", "On parallels") only where the check has nothing against that vise.
- **The page says each hold of its fixtures**, in the words of the Issues card, with the same buttons. The button of a
  built-in vise is "Put the part in the vise", on the page and in Issues. Other steel keeps "Seat on the stock".
- **"Grip depth"** is how much of the height of the stock stands between the jaws. It is a fact, not a check.
- **"Jaw opening" has no Set button.** The number lands when its field is left, as each number of the setup page does.
  "Open to stock" stands there while the stock asks for another opening.
- **A stock that a vise holds only turned** is offered "Turn the part 90 degrees and place" in the vise dialog: one undo
  step. The dialog says where the vise then stands, from the step itself, or why the step is refused. A stock that it
  holds neither way names the smallest listed vise that does.
- **Bars between the jaws are the pair of that vise**, also when they stand out at the end. "Above the jaws" puts them
  under the middle and names them. With two pairs in one vise the step is refused by name.

**Dropped.** A refit of the vise by each turn of the part, also from the older rows and MCP: a client that turns the part
does not expect a fixture to move. A mark (yes or no) for a fitted vise: each door that moves something would have to
clear it, and one that forgets writes over a placement of the user. A copy of the document through the project file: it
costs a save and an open for each click. A note under Cut Z of a Face that reaches the jaws: it is a row of the operation page.

**Cost to change later.** Small: the commands `vise_refit`, `vise_follow`, `vise_raise` and `vise_turn_place`, and their rows.
