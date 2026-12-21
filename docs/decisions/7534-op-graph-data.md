## #7534 - each node of the Operation graph holds its data, as `label: value` rows

The maintainer's order (on the snarl head a89119a78): "the egui nodes
needs to hold the actual data that goes into each node, not just an empty
node. Doesn't need to be editable for now, but a `label: <input>` so we
know what each node in the graph interfaces does."

**Decided.**
- Each node shows one read-only row for each port: `label: value`. The
  label names the direction, the node at the other end and the data
  (`In from Guides · guides`, `Out to Cuts · levels`). A value that a stage
  reads from the operation itself is `In from operation · <name>`; it has a
  square pin and no wire. A wired row has a round pin, and each trace wire
  joins the Out row that names its target to the In row that names its
  source. So the graph reads as a data flow.
- The port list of each node follows the chain of stages in
  `docs/design/path-kernel-k0-rev3.md` section 2.1 (region, guide, order,
  load, link, entry/exit) and the stage signatures in `crates/pathkernel`
  (`GuidePlanner`, `OrderPlanner`, `LoadPlanner`, `LinkProof`,
  `EntryPlanner`), read only. No node and no wire was added: the eight
  nodes and eight wires of the first head stay.
- The values come, in this order, from (1) the operation's stored
  parameters, (2) the provider's reading of a stage output, (3) else the
  word `not available`. No value is made up.
- The model is in the app crate (`operation::stage_ports`,
  `operation::stage_values`); `StageNode` gets `ports`. The pane only draws
  them.
- Heights show the stored height: the Z of a fixed height, else its
  expression (`model top +2.0`). They are not resolved against geometry,
  so a still frame computes nothing derived (frame cost rule of
  `crates/ui/AGENTS.md`). Lengths show in the document unit. A value that
  is not finite reads `invalid`.
- Boundaries show the selection (stock outline, entity, or the count of
  picks, faces and chains and the entities). The loops (count, closed,
  length) are the region stage's output: `not available` until #7536.
- Coolant is not shown: no stage of the chain reads it (the post does).

**Dropped.**
- Resolve the heights and the boundary loops each frame: derived geometry
  on a still frame, and a cache needs its one writer to invalidate it.
  Recommended for #7536, where the provider reads the region stage.
- Editable values: the order says not editable for now.

**Owed to #7536** (the real stage outputs, blocked on the path-kernel
stack): the Out rows of Guides, Order, Load control, Cuts, Links and Entry
and exit, the wired In rows that read them, and the Boundaries loops row.
