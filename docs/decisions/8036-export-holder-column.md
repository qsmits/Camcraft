## #8036 - The Holder column of the exported tool list reads the tool's holder

**Decided.**

- `camcraft_app::tool_holder_read` is the one reading of "what holder does this
  tool have": `read(tool, body)` and `of(world, entity, tool)` give a
  `ToolHolder` (library holder, drawn, assembly, imported body, holder
  cylinder, none). The order is the tool body's own: library reference, then
  component stack, then drawn profile, then any other body. Without a body the
  stand-in cylinder of the tool's own numbers, else none.
- `tool_list_export::rows` uses it. CSV and plain text say the same words:
  `BT40 ER32 x 115.000` (gauge length plus projection, mm), `Drawn`,
  `Assembly`, `Body <file name>`, `D x L`, `none`. The CSV quotes a cell with a
  comma or a quote as before. The columns and their order do not change.
- The text Holder column is at least 20 wide and grows to its longest cell, so
  no name is cut and the Operations column stays aligned.
- A tool with no body reads `D x L` or `none` exactly as before: a document
  whose tools have no body gives the same bytes.

**Why.**

- The old cell read `holder_d x holder_len` only. A tool with a library, drawn,
  imported or assembled holder was listed as `none` or with the numbers of a
  stand-in cylinder, on the paper the operator sets up from.
- The Document tool list (#7024, PR #8031) has the same words in
  `list_holder.rs` in the ui crate, which the app crate cannot read. After both
  merge, that list can call `tool_holder_read::read` and drop its own reading;
  its short texts (`No holder`) stay its own.

**Checked, no change.** The setup sheet's tool list has no holder line; the G-code
tool comments, the script report and the MCP `get_job` tool entries do not
print a holder column from the stored numbers. The setup sheet could gain a
holder line: a feature, not this fault.
