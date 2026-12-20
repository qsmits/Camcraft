## #7307 - Index history cuts by XY reach

**What was decided.** A carried-stock region classification and a column
read walk only the history cuts whose XY bounds can meet that query.
The bounds are the union of `Cut::reach` and `cut_current_bounds`. Each
of the two is judged before they are joined; a cut with a side that is
not finite is walked by every query. The hold scan pays that count, the
same cuts it walks, and never less than one: a read that meets no cut
still costs one unit. The index is a uniform grid of at most 4096 cells,
from 2 mm up in doublings. A coordinate outside the grid goes to its
nearest edge cell, so no cut is lost there. Where no finite cell gives
such a grid, every query walks every cut. A cut that would cover more
than 64 cells is walked by every query. Each change of the cuts clears
the cached index, and a clone starts without one.

**Why.** #7147 measured the hang: a close nest splits into hundreds of
regions and each region read every cut (about 137,000 on that job), so
the hold check spent `SCAN_WORK_BUDGET` and the post was held as "could
not be judged". The vise on the same job was already judged. Skipping
cuts that cannot meet the region leaves that vise and the #1580 pins
on the same verdicts, and lets the close contact finish inside the
budget. The floor of one unit keeps the budget a stop: with free
regions, a fixture that no cut reaches could split without end and a
scan with no work left could answer "clear".

**Known limit.** A cut turned side-on is open along its tool axis, which
then lies in XY. Its bounds are not finite, so every query walks it, as
before this change.

**Considered and dropped.**

- Charging the full cut list and only skipping inside the loop: the
  budget would still be spent, and the post would still be held.
- A region that meets no cut for free: see **Why**.
- A tree instead of a grid: the exact read already lists cuts in tiles.
  A grid of a few millimetres is enough for a region of about a
  millimetre, and it stays a single file.
- Caching the index in a `RefCell`: `History` is shared across threads
  through `Arc`, and `RefCell` would make that `Arc` not `Send`.
- Caching by the cut count alone: a refused call that drops its cuts and
  a later call that adds as many would read the index of the old cuts.

**Cost to change later.** The grid lives in
`crates/sim/src/stock_sim/cut_reach_index.rs`. A different cell size
changes which cuts share a cell, not the verdict, as long as every cut
that can meet the query is still returned. The unit of the budget stays
one cut read. `Cut` and its laws moved from `carry_history.rs` to
`carry_cut.rs` without a change, to keep the file under 400 lines.
