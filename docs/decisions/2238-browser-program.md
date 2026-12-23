## #2238 - Keep the Browser sequence and tool count for each setup

Keep the rows in program order and the distinct tool count for each setup until the history or observed document inputs change. The Browser still reads selection, visibility and generation progress live. A pointer move can change the highlight without making the Browser order operations or count tools again.

The path overlay's order leaves out Pause and Home. Reusing it would lose rows. The Browser keeps the names and entity IDs of its own sequence and uses the existing setup membership rule. This costs storage proportional to the row count. A narrower revision would also have to follow direct changes to operation tools, setup membership, entries and row order.
