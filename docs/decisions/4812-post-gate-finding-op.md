## #4812 - The MCP post_gate finding of a program gouge names its operations

**Decided.** The #6545 work added ` - reached by <ops>` to the program
gouge text (point 1 of the issue). The MCP `verify` finding of that problem
still had `"op": null` (point 2). Now the gouge clause gives the same op
list beside its text, and it rides to the MCP finding:

- `ops`: the labels of every op whose feed or plunge moves reach the worst
  cell, in program order. It is the list that the text names, with two
  differences: the text caps the names at 5 (`ops` is not capped), and the
  text names op keys while `ops` gives operation labels (as `op` does on
  every other finding), so the two differ after `rename_operation`. A
  finding that names no op has no `ops` key, as before. Only the program
  gouge finding carries `ops`; other post_gate findings do not.
- `op`: that op's label when exactly one op is named. When two or more ops
  reach the cell, `op` stays `null`.
- The script gate (`cam.verify`, `cam.check`, and the MCP `gate` object)
  gets `problem_ops` beside `problems`: one list of labels for each
  problem, in the same order, empty for a problem that names no op. The
  key is only there when some problem names an op, so every other report
  reads as before.

**Why.** The issue proposes one method: for the worst cell, take the first
op of the program whose swept tool reaches that cell below the model. This
PR does not fill `op` that way. The reach test that #6545 built takes each
tool at its full radius at every height (`posting_sim_named.rs`), so it can
over-name a ball, cone or taper tool that only just touches the cell
height. With that test, the first op in the list need not be the op that
cut: a later op in the list can be the cause. So `op` is filled only when
the list has one op, where no choice is made, and `ops` gives all of them
so that a client can check each one. A sharper per-op test (a swept tool
shape at each height) could later make the first-op method safe; that is
a change to the #6545 naming, not to this finding.

**Not done (scope).** Point 3 of the issue: when the cut cannot be put on
one op, the message says so. Today a gouge that the naming cannot read (an
arc off the XY plane) or that another naming line explains first stays
unnamed, as #6545 decided; a program over two setups is named in the text
by the carried naming (`db12c2a64`), but its finding gets no `ops`; and
several named ops read "reached by A, B". A new refusal sentence for
those cases changes the gate text and its tests, so it is left for its
own change. The PR uses `Refs #4812`, and the issue stays open for point 3.

**Dropped.**
- `op` = the first op in program order when several reach the cell (the
  issue's proposed method): with the full-radius reach test it can name an
  op that did not cut (see Why).
- `op` as an array: other findings give one label or `null` in `op`, and a
  client that reads `op` as a string would break.
- Recomputing the naming in the MCP layer: it would plan the program a
  second time on a path that already refuses.
- Growing `posting.rs` or `script/api.rs` (both over the 400-line rule):
  the push and the pairing are in `posting_sim.rs` (`push_sim_clause`),
  and the JSON is in the new `script/gate_ops.rs`.

**Cost to change.** `sim_clause_named` and `push_sim_clause` in
`posting_sim.rs`, `GateReport::problem_ops` in `posting.rs`,
`script/gate_ops.rs` and the post_gate loop in `mcp/job/mod.rs`. Remove
them to go back to `"op": null`. The gate check itself is not changed.
