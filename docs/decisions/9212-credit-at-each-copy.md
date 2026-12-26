## #9212 - An operation in a pattern folder counts only on what each copy has

**Decided:** The drilled holes and the lowered stock ahead of an operation are read at each enabled copy of its pattern folder. The post writes one path at each copy, so the path may count only on what stands at all of them.

- **A folder ends no refusal.** A member is made two times (`rest::alone`, `operation::member`). First as an operation in no folder: the same code with the door to the copies closed, so its list of operations, its grid and its holes are the ones of before, and a cut of a folder with copy 1 off does not count (#9101). A refusal there is the answer. Then it is made with the copies, which can refuse too. Where the two paths are the same, the findings of both hold the post. Where the program ahead is the same data for the two (each operation ahead is in the same folder), it is made once.
- The first place is always one of the places that are read, also when copy 1 is off. So such a folder is refused where the operation in no folder is refused.
- An operation ahead that cuts each copy in the same way counts as before: it is in the same folder, or its own folder has a copy at each place, also through a setup turn. The path and the stamp of such a job do not change.
- For each other operation ahead the stock is read one time for each copy, in the frame of the plan (`rest::copies`). Its path is moved to where it cuts as that copy sees it, and the highest stock of all copies counts. So one Face over a plate, or one Drill that makes the holes of all copies, counts for a folder that holds only the next operation.
- The grid of what cuts them all is the one that a job without a folder has, from the same chain of kept grids. It is lowered to the highest grid of the copies (`rest::highest`). That second grid is the same for each operation of the folder, so it is kept in the store of the document. A cut that proves one height for the whole block (a Face) is that number, and not a sweep of each row for each copy.
- A through-hole of an earlier setup is written into the grids of the copies as open: each column that is cut through with the columns around it, and at its rim, or in the reach of a drill, each one that the exact record reads lower. The grids are laid over each other, and the record of one copy does not go with them.
- A drilled hole counts when each copy has it at the same place, as wide and as deep.
- A block that the setup declares over a carried stock (#9073, #9139) is read at each copy (`rest::declared_past`, `rest::declared_over`): the highest declared material of all places stands in each column, and only the operations of that setup cut it. So a copy over an empty part of a round, or past a side of the carried block, is not read as cut by the earlier setup. The edge of the plate is the edge of the two blocks together. That block is in the stamp of each member of such a folder. This can refuse a copy that is clear when another copy stands in such material.
- A low rapid of a holder or a wide shank (#9001) is clear when it clears the solid of the stock at each enabled copy (`operation::rapid_stack`). The block of the first place always stands. Two blocks cannot be in one place, so a copy stands on a block before it only when a point of the stock is found in the two. Without that proof the copy has a block of its own, and the path is read there as at the first place. No stored size of the stock decides, so a wrong one can only refuse more. An operation of an earlier setup can make the parts narrower, and then two of them can stand nearer to each other than their uncut blocks could: with such an operation the uncut shape proves nothing. Each copy is read against each of these blocks. A mesh of unknown fidelity is read as the box round it.
- The grid of the program ahead has the first block only. What a copy meets over it or beside it is read on a grid of its own, less the cuts of the path and of the operations ahead in the setup that cut each copy in the same way. What another operation cut there counts as standing, so a clear hop can be refused. The way round is a Retract over the stock.
- With more than 256 copies, or 256 blocks in the reach of the path, each such low rapid is refused.
- The post writes no tilted path of a folder, so a 3+2 operation there is held.
- What stands behind a clip is read at the first place, as before: a cut whose folder has copy 1 off does not count there, also for a member of a folder.
- When a copy meets nothing of such an operation, its cut does not count at all. The same holds for more than 256 copies or 1,000,000 moved moves.
- A tap, a thread mill, a pilot and a drill whose R plane is under the stock are then refused by the text that they have without a folder. The refusal begins with the number of the copy that lacks the hole or the cut. A pre-drilled entry goes back to the entry that the user asked for, with a note.
- The stamp has the program ahead as it was, the copies, and all the places of each operation ahead that is not in the same folder, also one that cuts them all: a place more can make a hole of another copy. So a folder that is made or changed after Generate, and a saved path from before this change, are out of date, and the post holds the job. No other stamp moves. An operation after one that is not in the folder is thus made again when a copy goes on or off, also where its path stays the same.

- Where no enabled copy meets the plate, nothing stands: such a hole is drilled in air.

**One plate or a block for each copy:** the document has one stock. A copy whose shift is shorter than the block along both axes stands on the same plate: past the edge of the plate it meets nothing. Any other copy is read as a block of its own, like the first one and not yet cut.

**One other path.** An operation in a room that is not at each copy (a copy has no cut, or a declared block has stock there), in a setup with a carried stock, was planned in the room of the first place. Its first rapid went under the uncut top, and the post was held. Now the higher stock of the copies counts, so the path is the one that the operation has with no room at all, and that path posts. No other refusal and no other hold ends.

**Why:** the Prime Directive. A tap, a thread mill, a drill and a mill went into solid at the second copy, and the program posted.

**Considered and dropped:**

- To count a cut of a folder with copy 1 off for an operation with the same copies, and to leave out the first place when it is off. The program does make those cuts, but each reading that did so let a job through that was refused before, and three of them were unsafe.
- To leave out each operation that is not in the folder. That refuses one Face over a plate and one Drill for all holes, which are good jobs.
- To read the copies in verify or at the post. That finds a bad path and does not plan a good one. The check of the moves of each copy is #3013 and #9210.
- A probe that sets the work offset between the drill and the operation. The credit of the drill stays as it is on `main`: to end it refuses each finish after such a probe.

**Limits:** a vertical rapid at a copy is not read, and no block that stands only because of a copy of another folder (#9270). The raw stock is the one at the first place. A stock that is a model or a cylinder and is higher at another copy is not read there, beside a block that the setup declares over a carried stock. The grid has the cell that the tools give, as for one place.

**Time:** a member whose program ahead is not the same at each place is made two times.

**Cost to change later:** two modules and one term in the stamp. No stored field and no file format changes.
