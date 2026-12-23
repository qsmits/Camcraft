## #7741 - A simulation shows each setup, and cuts its stock

**Decided.** While a job with more setups plays, the view shows the part, the
stock, the fixtures, the work zero and the paths as the setup of the playing
operation holds them, and goes back to the active setup when the simulation
closes. The active setup, the undo list and the document do not change.

The stock removal is calculated for one setup at a time: the operations of the
playing setup, on the body that the setups before it leave (the one that the
page of the setup shows) or on its own block. A setup border starts the next
one, with the same "calculating" wait as the start of a simulation.

**Why.** The moves of an operation are in the frame of its own setup. Before,
the tool of Setup1 moved over the part as it lay in Setup2, and a job with two
setups showed no cuts at all.

**Not changed.** The program verdict, the collision checks and the post never
read this view. They cut each operation in its own setup and carry the stock.

**Dropped.** One field for the whole program: the field does not turn over, and
a second kept removal for each setup costs memory for a jump back only.

**Cost to change later.** Low: view state, no file key.
