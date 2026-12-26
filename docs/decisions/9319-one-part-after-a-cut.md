## #9319 - After an earlier setup, a copy stands on the first part only when that part meets itself

**Decided:** A copy of a pattern folder that is nearer than the uncut block is wide counted as one on the first plate, with air past the edge of it. An earlier setup can make the part narrower, and then two parts fit there. Now the part as the earlier setups left it is laid over itself with the shift of the copy (`rest::one_part`). Where a patch of the two is solid at one height, they cannot be two parts, and the copy stands on the first one. Else the copy can have a block of its own, uncut.

- One owner for two readers: the program ahead (`rest::copies`) and the rapids at a copy (`operation::rapid_copies`). Before, they read the same copy in two ways.
- With no cut in an earlier setup the rule of #9212 stays: the uncut block is the proof.
- The patch is 1 mm to each side, and 0.5 mm high. The column body holds more than the true part at an edge, so one column is no proof.
- What an earlier setup cut beside such a copy does not count there. Two uncut blocks could not stand that near in that setup, so it cut the first part. This is only for a copy that is nearer than the uncut block; further away it counts as before.
- An earlier operation that is on but is not in the body (a folder with copy 1 off, a kind that the body does not have) proves nothing.

**Why:** The Prime Directive. A tap with a copy 26 away, and a drill at the first place only, went into solid at copy 2, and the program posted.

**What is out of date:** A path in a folder after an earlier setup that cut, once. The mark in its stamp is new there. No other stamp moves.

**Considered and dropped:**

- To give each copy a block of its own as soon as an earlier setup cut. A plate that Setup1 only faced or drilled is one plate, and each job on it would be refused.
- To read the second part as cut like the first one. The program does not say it, and an uncut block can stand there.

**Limits:** A cut that the column body does not have (a slot under an edge) can leave a gap that the proof does not see. A part that surely fits in the gap of another one counts as a second part.

**Cost to change later:** one module, one reading in the simulation and one mark in the stamp. No stored field and no file format changes.
