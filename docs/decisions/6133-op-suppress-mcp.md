## #6133 - suppress an operation over MCP; the default 3D Top stays

- **Chosen:** one tool, `set_operation_suppressed { name, suppressed }`. It
  runs `EditOperationParams::with_suppressed`, the command of the GUI's
  right-click Suppress / Unsuppress row (#110), so the document state, the
  undo step and the program membership (`active_program`, #5855) are the
  GUI's. `get_job` shows `suppressed` on each operation row.
- **Why one tool with a boolean:** the GUI's command is one command with a
  flag (`CommandKind::SuppressOperation { name, suppressed }`), and
  `edit_program_entry` and `edit_pattern_folder` already take
  `"suppressed": boolean`.
- **The state it already has** answers `"changed": false` and adds no undo
  step. An agent can ask for a state without reading it first, and an undo
  never takes back an empty step. Dropped: a refusal (as `set_units` does) -
  it makes an agent read `get_job` before each call for no safety gain;
  and running the command anyway (as `set_operation_coolant` does) - it
  leaves an undo step that changes nothing.
- **Not in `edit_operation`:** suppression is not a kind parameter, and the
  params patch refuses unknown fields by name. Dropped.
- **Test placement:** `crates/app/tests/mcp.rs` is over 400 lines, so the new
  file `tests/mcp/op_suppress.rs` is declared from `tests/mcp/program_entry.rs`
  (the other way out of the program), not from the suite root.
- **Point 1 of the issue (default Top of a 3D operation) is not changed.** On
  main at 8912dd079 the reported note does not appear after a Face that cuts
  to the model top (`face_to_size`): the program ahead's surface lowers the
  stock top (#1559, #5641, #6555). It appears after a Face added with its
  defaults, whose Cut Z is the stock top: that Face removes nothing, so the
  note is true. Which default Top a 3D kind should have (model top, stock
  top) changes where the first descent and the rapids start, so it is a
  design decision for the maintainer, not taken here.
- **Cost to change later:** low. The tool is a thin door over an existing
  command.
