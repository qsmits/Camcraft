## #8682 - The sheet and the chuck tick read the block that comes in, and a large mesh error is said

**Decided.**

1. **The setup sheet has the real extent of what comes in, or it says that this is not known.** A setup that takes over
   the stock keeps the copy that `CreateSetup` made, and that copy does not follow its source. The sheet printed the
   copy. It prints one box now, in the frame of the setup of the sheet, as PART ALIGNMENT says.
   - Nothing cut the block: the extent of the block itself, turned. A round bar that turns about its own axis stays as
     wide as it is. The box round a turned box (`effective_stock_aabb`) is not used: it is too large.
   - A setup before cuts it: the program simulation, never past the block.
   - The simulation reads an old copy on its way (#8681, or its clip to a later setup), or it leaves a cut out (a wire,
     a torch, a jet), or it has only a hull after a turn: "incoming not known", with the reason, and
     the uncut block, named as uncut.
   - Its grid does not give the sides exactly (a model, a side that was cut): the numbers, and how far they are known.
   - The block leans: the box is the room that it takes. Where the carry is refused, the sheet is as before.
   - An oracle test turns and cuts the facets itself and compares: three blocks, ten turns, five programs, old and equal
     copies.
2. **The tick "Fit to the stock" of a new chuck reads the same block.** Where the carry is refused (a lathe), it reads
   the own copy, as before.
3. **A known mesh error over 0.1 mm is said.** In a stock that no operation cut yet, a known error is the allowance of
   the seat check. A jaw 0.3 mm in the stock, with an error of 0.5 mm, had only the general line of each imported
   fixture. A second warning names the error now. Up to 0.1 mm nothing changes. No verdict gets looser.

**Why.** The operator clamps by the sheet. The document knows which block comes in, so an old copy is a wrong number.

**Dropped.**

- The simulation, the turning radius, the work box of the read-back and the profile plane also read the own copy. They
  are not changed here: with a source that is smaller than the copy, they could accept a program that is refused today.
- The block with its size and place in the frame of the source setup. In a setup that is turned by 90 degrees these
  are wrong numbers for the operator.
- An answer "I checked the seat" for a clamp between two blanks in one box stock. It would let a held program post.

**Cost to change later.** Small: one function for each reader, all over `setup_stock::effective_stock_*`.
