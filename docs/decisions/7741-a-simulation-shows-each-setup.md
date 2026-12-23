## #7741 - A simulation shows each setup, and cuts its stock

**Decided.** While a job with more setups plays, the view shows the part, the
stock, the fixtures, the work zero and the paths as the setup of the playing
operation holds them, and goes back to the active setup when the simulation
closes. The active setup, the undo list and the document do not change.

The stock removal is calculated for one setup at a time. A setup border starts the
next one, with the same "calculating" wait as the start of a simulation. A setup
with its own block cuts that. A setup that takes the stock over starts from the
cuts of the setups before it: their moves cut the first block once more in the
display field, and that field is turned into the new setup by its own index law
(`SdfField::turned`), so nothing is sampled a second time.

**At the border.** The removal is built on the playback's worker. The playhead
waits and no stock is drawn, neither the block of the new setup nor the one before.

**When it cannot.** A part that is put on its side, a rotary or turning operation
before the turn, a program that goes back to an earlier setup, and cuts that take
more than 10 seconds to make once more (given up once for each version of the
document): the view shows
the body that the checks measured, without the cuts of that setup, and says so.
That body is measured on a worker too, on a copy of the document (1.6 s for
68,000 moves), and kept for the version of the document.

**Why.** The moves of an operation are in the frame of its own setup. Before,
the tool of Setup1 moved over the part as it lay in Setup2, and a job with two
setups showed no cuts at all.

**Not changed.** The program verdict, the collision checks and the post never
read this view. They cut each operation in its own setup and carry the stock.

**Dropped.** The measured body as the start of the cuts: it is known as columns with
steps, drawn as open surfaces, and it cannot be cut. A kept removal for each setup:
memory for a jump back only.

**Cost to change later.** Low: view state, no file key.
