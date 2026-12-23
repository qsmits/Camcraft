## #8078 - A setup on a copy of a stock that is larger now holds the post

**Decided.** The post gate has one more clause, `copied_stock`
(`crates/app/src/setup_stock_copy.rs`). It holds the post when all of these
are true for a setup with an operation in the program:

- the setup starts from its own stock (picked, or by the rule of #317);
- that stock still has the tag `CopiedStock`: `CreateSetup` copied it, and
  no `SetStock` changed it;
- the stock of the source setup, turned into the frame of the setup, stands
  more than 0.001 mm outside the copy.

The text names the two setups, the length and the side, and the two ways
out: set the stock of the setup again, or take what the setup before it
leaves behind.

**Why.**

- **The tag tells a stale copy from a different piece.** The issue asks how
  the user says "smaller on purpose". A stated stock is that word already:
  `SetStock` removes the tag. #320 stays as it is: an own stock in a
  different hold is a new block, and a stated one is never compared.
- **The clause judges the same hold too.** There the own block is a clip. A
  clip that is too small removes material from the simulation that the
  machine still holds.
- **The blocks are compared, not what the cuts leave.** This can hold a
  program whose first setup removes all of the added material. The user then
  states the stock of the later setup. A wrong hold has a way out; a rapid
  into standing material has none.
- **A box and a bar are read in their own frame**, point by point, so a block
  round a copied bar of the same bounds is found at its corners. A copy of a
  model is read by its bounds.
- **A copy of a copy is compared with the first stock** of the chain that is
  not an unedited copy itself. A setup between with no operation is not in
  the program, so nothing else finds the difference. A setup between that
  takes what the one before it leaves stands on the stock that it carries. A
  stock that the user stated ends the chain.
- **Its own gate kind.** The MCP and CLI answers show it as `gate_kind:
  "copied_stock"` (#5859: a new clause adds one kind).

**Dropped.**

- A third stock source, "a different piece of material": a new file field and
  a new choice, for a word that `SetStock` already gives.
- A tick "smaller on purpose" that is kept with an amount: the same.
- An advisory only: the program of the issue would still post.
- A copy that follows the source stock: a silent change of the stock of a
  setup that the user can have placed for a different clamping.

**Not covered.** A stock that the user stated for the later setup, and that
the source stock outgrows after that. The document cannot tell that case from
a different piece. A copy whose source setup was deleted: the document no
longer says where the copy came from.

**Cost to change later.** Low: one module and one gate kind. No file format
change.
