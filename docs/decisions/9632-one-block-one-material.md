## #9632 - A setup that takes over a stock reads the material there

**What was decided:** the material of a setup's operations is the word of the stock that the
setup works on. For a setup with "What the setup before leaves behind" that is the stock of an
earlier setup, found anew at each reading (`stock_material::of_setup`). The speed of the
operations, their seeds, the suggestion and the checks of the post all ask it. Before, such a
setup read its own stock, a second word for one block, and nothing kept the two equal.

- **The page and the simulation both name another block.** A setup whose page says "its own
  stock" reads its own word, as before. For one that takes over a stock, `source_setup` follows
  the way of the program simulation (`stock_sim::route`), from cut to cut. A copy of the datum
  that no operation uses is passed there, so its old word is not read.
- **Nothing is copied.** A stock of its own keeps its word for the day that the setup goes back
  to it. A setup without a stock of its own has the material too.
- **The document's material** speaks where the stock of the block states none, as before.
- **A pick** on the stock page, or by `set_stock_material`, is for the block. The page of a setup
  that takes over a stock says whose stock it is.
- **The feeds only go down with the speed** (`commands/block_material.rs`, `lower`). The speed is
  read from the row of the material each time, and nobody states a feed with it. So each feed of
  the operation goes to the lowest of the one that stands, the one of the tool's row
  (`reseeded_params`; for a turning kind the feed of its insert, #9631) and the one that keeps the feed per tooth at the new speed and with the
  edges of now, as a whole number; each step to the lower of the first two. It is in the same
  undo step, and the status line says how many operations have lower feeds. A number that was no start value and lands on one of the new material goes one step
  under it (F99 for F100), so that no later pick takes it for one.
- **A pick keeps its law** for the operations that it reached before this change (the material
  is for their own stock, or for the document): a seed goes to the row, also up, and a typed feed
  stays. An operation whose material stays is not touched. An operation that it reaches only now, because its setup takes over the stock, only goes
  down.
- **A project of before** in which such a setup ran another material opens with that material and
  posts the same program (`SetupDef::own_material`). The stock page says it, and the next pick,
  also of the material that the page shows already, gives both one. The open, each post and the
  Issues card name such a setup that cuts, both materials and the way out
  (`stock_material_kept`). It is a warning and no refusal: the program is the one of before.
- **Project version 116, in two cases:** a setup has the key `block_material`. `true`: the
  material of the stock that it takes over is not the one that an older build reads for the
  setup, so that build would post another speed and must refuse the file. `false`: the setup
  keeps its own material. The file says that by itself, also when both materials are the same at
  the moment of the save, and an older build would lose the word at its next save.

**The doors** that change the material in force of an operation, each with a test in
`stock_one_block`:

| Door | Who lowers the feeds |
|---|---|
| another stock source | the history, around each command |
| a stock that is deleted, or made again | the history |
| a setup that is deleted | the history |
| a setup that turns, also when that moves the places of the operation | the history |
| another order of the setups (refused where it changes the setup before one that takes over) | the history |
| a cut in a setup between that is made, deleted, or switched off | the history |
| an operation that moves to another setup | the history |
| a paste, also when the setup changed after the copy | the paste, with the speed and the edges at the copy |
| a cut recipe that was saved with no material | the recipe, with the speed of the tool without a material |
| a pick for the stock or the document | the pick (see above) |

There is no command that duplicates an operation other than copy and paste. A cut recipe with a
material is refused on another one, as before.

**Why:** #9632: a block of steel was cut with the speed of brass in the second and third setup.

**Dropped:**
- To copy the material to each stock of the block. It destroys the setup's own word, a setup
  without a stock has no place for it, and a stock that is made again has lost it.
- To give each seed the feed of the new row at every door. A typed feed that equals a row is read
  as a seed, so it can go up.
- To read the stock of a setup between with no cut, in the same hold and of the same size. For the
  simulation that is the same block, also when somebody picked another material for it.
- To scale the feeds when somebody edits the speed of the tool or of the operation. He states that
  speed himself, and the material is the same.

**Cost to change later:** one function for the reading, one for the feeds, one key in the file.
