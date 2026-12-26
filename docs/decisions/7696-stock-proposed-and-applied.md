## #7696, #7698 - The stock is proposed, and fields apply when they are committed

**Decided.**

- The import of the first model of a new job puts a block around it, with the room of the Stock page (2 mm) on each side, in the same undo step. The stock is marked as a proposal (`ProposedStock`).
- **A proposal starts no cut.** No operation of the setup generates until the user presses "Use this stock" or sets the stock. Before, such a setup had no stock, and an operation that measures from the stock did not generate. So a program starts from a stock that a person stated, as before. The Issues card has one row, "Check stock", that stops the post.
- Each `SetStock` states the stock and takes the mark away. A copy of the setup, a delete with its undo, and a project file keep it.
- The proposal follows the models until the user states the stock: an import, a move, a replace, a delete and their undo put the block around what is there then, with the same room. It is no undo step of its own. A stated stock never moves by itself; a review row says when the model is no longer inside it, and the post is not held (a stock smaller than the part can be meant).
- A project with a proposal steps to its own file version (`PROPOSED_STOCK_PROJECT_VERSION`), a conditional step like the one for `max_chip_load`. An older build would ignore the key and read the proposal as a stated stock; now it refuses the file by its version. The step ends when the user states the stock.
- Nothing is proposed when the setup has a stock, when the document has an operation (its input would change), or on a machine of another kind than these: a mill gets a block, a lathe a bar and a wire EDM a plate. MCP and the CLI propose nothing.
- There is no Apply button on the Stock page and no "Set origin" on the Work zero page. A committed value, a choice or a click is one undoable command; a drag is one command, at the release. A refused value shows its reason and the field goes back to the document. An edit is not lost when the next click opens another page.
- The size is "Around the model" (Add sides, Add top, Add bottom) or "Fixed size". The document stores the block only, so the mode is a choice of the page: it is read from the block when the page first sees it. "Fit to Models" is the choice "Around the model".

**Not taken from the design.** The work zero is not proposed at the stock top. A program zero that nobody chose is a wrong cut on the machine, and today a work zero that is not placed is visible as such. One click places it.

**Considered and dropped.** To let operations generate from a proposal and hold only the post: a toolpath would then exist with less confirmed than today.

**Cost to change.** `stock_proposal::problem` is the one gate; `setup_commit.rs` is the one place that queues the edits.

**Added at the merge with main (24 Dec): the post is held too.** The generate gate does not see a path that a project file already carries. A file with a proposal mark and a cached path would have posted. Now `stock_proposal::program_problems` holds the post with the gate kind `proposed_stock`, for each setup with an operation that is not suppressed. A new gate kind is a new name in the MCP answer (`posting_gate_kind.rs`); a client that does not know it shows the text. Dropped: no gate and only the Issues row (the window shows it, MCP and the CLI do not).
