## #9220 - A block that the program only probes stands beside the own block of a later setup

**Decision.** The post clause `operation::standing_path` (#9175) also reads the block of
a setup that the program enters before its first cut. A setup probe measures that block
in the same program, so the block is there, uncut. A path of a later setup with its own
stock in the same hold is judged against it.

**Why it was not read.** A probe is no counted cut, and the program simulation starts at
the first cut. So the clause got no stock, or a stock without the probed block. It read
the uncut blocks only where the simulation refuses.

**How.** `standing_way` had a walk from setup to setup for the refused case. The same walk
now starts at the block of each setup that the program enters before its first counted
cut. It cuts what the simulation cuts. A path is judged against each of these stocks and
against the stock of the simulation, each by itself. The first refusal is the message.

**No stock stands in for another one.** The first version used the walk in place of the
simulation. A walk keeps the block that it starts on and only clips it, so a larger block
of a later setup was lost, and a hold that the simulation gave was lost with it. The
review of the first head found this.

**The same for an undercut tool.** It takes no column down, so a setup with only such a
cut is read as uncut too: more stock, never less.

**A cut at another copy only (#9249).** The simulation does not count a member of a
pattern folder with copy 1 off (#9101). So such a member does not end the search for
uncut blocks. The walk cuts each member at the places that the post writes
(`placed_sections`): at each copy that is on, and not at copy 1 when that is off. The
block stands at copy 1, and the stock that copy 2 took away is gone. The version before
left the cut out, and refused jobs that are clear.

**A model as the own block, inside a probed block, is held.** #8911 says that the model
is what stands when nothing cuts the block before it. Here the program touches that block,
so it is there. #9175 still does not hold this case when the program does not enter the
setup of the block.

**Not covered.**
- The stock of the simulation itself. Where it counts a cut, it still leaves out the cuts
  of the other copies, so a clear job can be held, as before. The height of a setup probe
  reads that stock too (`rest::standing_stock`), and does not change here.
- A setup before with a block and no operation. The program does not show that the block
  is there. #9210 has that decision.
- A larger block that is only probed after the first cut of the program. The walk starts
  only at the setups before that cut. #9218 compares the stated blocks.
- A setup with only a wire, a torch or a jet: what they leave is not judged (#9175).

**Dropped.**
- To count a probe as a cut in `rest::standing_stock`: the stamps of the setup probes and
  the first traverse read it, so files without this fault would become stale.
- To use the walk for each job: it is a second simulation, and the first one is right
  where the program cuts first.
- To join the stocks into one grid: their cells differ, and a read again adds an error.

**Cost to change later.** Small. The rule is two functions, `stocks` and `entered_uncut`.
