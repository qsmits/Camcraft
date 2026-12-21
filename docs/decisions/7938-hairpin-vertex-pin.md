## #7938 - The hairpin region check keeps a crossing at a vertex

**What was decided.** The margin of `meets` in
`crates/pathkernel/src/hairpin/check.rs` stays as it is: an edge takes a
crossing with t from -1e-9 to 1 + 1e-9. The margin came to `main` with PR
#7639 (commit 645502b5b), without a test. This PR adds two unit tests and
changes no planner code.

**Why.** The review of PR #7639 found no input that loses a crossing. Such
inputs are common. A search over circle centres on a grid of 0.1 mm (a square,
a diamond and a kite as the island, radius 2 to 8 mm) found 2248 circles that
go into the island at a vertex and lose the crossing on both edges with the
range 0 to 1. The example of the first test: the centre (11.2, 19.2) and the
vertex (16, 16) give t = 1 + 2.2e-16 on one edge and t = -1.1e-16 on the next.
With the range 0 to 1 the check then says that an arc is in the clear although
it goes 0.97 mm into the island.

**Considered and dropped.**

- A proof in the code that the loss cannot happen: it can happen.
- A test through the whole stage: the fronts of a real pocket put no arc
  exactly on a vertex by choice, so the test would not show which range is used.

**Cost to change later.** Low. The two tests read `meets` and `leaves` only.
