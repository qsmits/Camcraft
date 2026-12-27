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
- **A fitted vise goes with a changed stock** (`StockInVise`), in the undo step of the stock, when the stock is changed on
  the setup page. "Fitted" is a mark in the file (`fitted`): the fit of a new vise and "Seat on the stock" set it, a place
  that the user types takes it away. The vise stays when the user placed it, when its opening is not the width of the
  stock, and when it cannot hold the new stock. Then the stock still changes, the status line says why the vise stays,
  and the seat check of #8378 holds the post. MCP `set_stock` and scripts move no fixture. A file from before has no mark: its
  vises stay.
- **The page says each hold of its fixtures**, in the words of the Issues card, with the same buttons. "Put the part in
  the vise" is "Seat on the stock" of a built-in vise.
- **"Grip depth"** is how much of the height of the stock stands between the jaws. It is a fact, not a check.
- **"Jaw opening" has no Set button.** The number lands when its field is left, as each number of the setup page does.
  "Open to stock" stands there while the stock asks for another opening.
- **A stock that a vise holds only turned** is offered "Turn the part 90 degrees and place" in the vise dialog: one undo
  step. A stock that it holds neither way names the smallest listed vise that does.

**Dropped.** A refit of the vise by each turn of the part, also from the older rows and MCP: a client that turns the part
does not expect a fixture to move. A note under Cut Z of a Face that reaches the jaws: it is a row of the operation page.

**Cost to change later.** Small: two commands in `commands/vise_refit.rs` and `commands/vise_raise.rs`, and their rows.
