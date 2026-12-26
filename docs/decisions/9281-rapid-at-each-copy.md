## #9281 - Each rapid of a pattern folder is read at each copy, with the whole tool

**Decided:** A path in a pattern folder is judged one time and posted at each enabled copy. Now each rapid of it is read at each of those copies, a lateral one and one straight down, with the cutter, the shank and the holder (`operation::rapid_copies`). A rapid that meets stock at a copy holds the post. A note names the first such copy.

- The laws of the first place stay as they are. They read the block of that place. What a copy meets over that block or beside it is read here, on a grid of its own.
- That grid is the stock as the copy has it, less what the program cuts there before it (`rest::cuts_there`): an operation of the same folder at this copy, one of another folder at each of its copies, and each other operation at its own place. A cut that cannot be read counts as not made.
- The solids are read first, as in #9001 and #9212: a tool that is clear of each block needs no grid.
- A rapid straight up is not read. It starts where the move before it ended.
- The traverse from one copy to the next is at the clearance plane, and the first-traverse law (#2901) holds a plane under the top of the block.
- An undercut kind is read too: its cutter goes down beside the wall as each other one. The rotary, radial and turning kinds have their own laws.
- A block stands at the first place, and one at each copy that does not surely share it. That proof is not made between two other copies, for where the block of the one is, is not known. So a copy more never ends a hold. Before, copy 4 could "stand on" the block of copy 3, and its own block was not read.
- The place of copy 1 is read too when copy 1 is off, as for a path in no folder (#9212). So a copy can only add a refusal.
- A mesh that is no closed shell, or one of unknown fidelity, is read at a copy as the box round it. The first place reads it as before.
- The mesh error of a stock grows the raw stock on that grid, to the sides and up, and not the tool. What a cut took is exact. Else a cutter does not fit into its own slot in a round bar.
- A path that is all over the first block meets nothing past it, so a folder on one plate costs nothing more. That holds for more than 256 copies too. With more than 256 copies, and a path that goes over the edge, each low rapid is held.

**Why:** The Prime Directive. A drill beside the block at copy 1, and in the middle of it at copy 2, went 18 mm into solid at rapid, and the program posted.

**What is out of date:** Each path in a folder that is posted at more than its own place, when it can go at rapid under the stock top. The copies, and the places of the operations ahead, are in the stamp. So such a path is made again one time after the update, and each time that a copy goes on or off or a folder ahead changes. A folder that is made after Generate holds the post until the next Generate: before, such a path stayed fresh and was not judged at the copies. No other stamp moves. No project file in the repository has a pattern folder.

**Considered and dropped:**

- A special rule for the R plane of a drill at a copy. A mill and a tap have the same fault, and so has the cutter on a low hop.
- To read the copies at the post. The user would see the fault late, and the path would read as good until then.
- To hold each low rapid when the mesh of the stock is no closed shell. A file with one turned facet then holds each folder, and the box is a safe bound.
- To let two copies far from the first block share one. With copy 3 on, a job then posted that is held with copies 1 and 4 only.
- To count the cuts that are the same at each copy only, as #9212 did for the holder. That holds a clear job where a slot was cut at the place of copy 2 alone.

**Limits:** A feed at a copy is not read, nor is a holder that sinks beside the hole on the drilling feed there (#3013). A low hop beside a second plate can be held: two copies on it have a block each. A block that stands only because of a copy of another folder is not read (#9270). What an earlier setup cut in the stock past the first block counts as standing: in the random jobs that holds 3 clear ones. What an earlier copy of the same path cut counts as standing too, where it is not in the first block.

**Cost to change later:** one module, one reading in the simulation and one term in the stamp. No stored field and no file format changes.
