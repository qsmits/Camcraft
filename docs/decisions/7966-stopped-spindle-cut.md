## #7966 - a cut made with the spindle stopped is a finding

Rework after the review of PR #7979 (review 6440866731).

### The stopped-spindle check has three answers, not two

**Decided.** A feed, arc or cycle move with the spindle stopped is a finding
when the stock model proves a cut, clean when the model proves that no point
of the flute is in material, and named not judged (with its NC line) in each
other case. `PASS spindle` of `camcraft-sim check` needs each watched move
proved clean.

- `camcraft-sim check` (`crates/simview/src/check/stopped.rs`): the read uses
  the full tool radius. The stock field answers a read with the distance at
  the centre of the read's cell, so a read can be wrong by half a cell
  diagonal (0.87 cell). A cut is proved by a read deeper than 0.9 cell. Clear
  is proved when each read is more than 1.9 cells clear (0.87 for the cell,
  1 for the spacing of the reads). A move over the stock top is clear with
  no read.
- `simulate_nc` (`crates/sim/src/verify/nc_spindle.rs`): the rapid law's
  probe (footprint less the tolerance) proves a cut. A flat cutter 1.5 cells
  wider proves clear. Between the two the move goes to
  `RapidStockOut::spindle_near`, and the report gets a note with the line.

**Why.** The first version reused the rapid tolerance (one cell in from the
rim, one cell deep). A 0.5 mm slot and a 1 mm side cut printed `PASS
spindle`. A rapid next to a wall is legal, so the rapid law needs that
tolerance; a stopped tool that removes any stock is not legal.

**Dropped.**
- Thresholds near zero on the field read ("depth near zero"). The field is
  read at cell centres, so a tool that only touches a wall that it cut before
  reads up to 0.87 cell deep. A threshold under that gives false findings on
  a retract along a finished wall.
- A cut of each watched move into a copy of the stock, with a compare. `Stock`
  has no compare, and the copy for each move of a program with no spindle word
  is costly. It has the same resolution limit.

**Cost of the choice.** With the default cell (tool radius / 8) a 0.5 mm deep
slot is "not judged", not "fail", and a stopped-spindle feed that touches or
runs within about two cells of material is "not judged" also when it cuts
nothing. A finer `--cell` moves both limits. For a ball end only the read on
the tool axis proves a cut (the ball is narrower than its radius near the
tip); its other contacts are "not judged".

**Not changed.** `NcSimReport::is_clean()` does not read the notes, as for
the other "not judged" notes of `simulate_nc` (no target model, no machine).
A change of that rule is a change for each such note and is not part of this
PR.

### The spindle is stopped after a tool change

**Decided.** The G-code reader sets the spindle state to stopped at `M6`
(`crates/gcode/src/tooling.rs`). An `M3` or `M4` of the same block is applied
after the change. Both checks read that state.

**Why.** RS-274/NGC (NISTIR 6556, section 3.7.3): after a tool change the
spindle is stopped. `S8000 M3`, `T1 M6`, then a cut gave no finding.

**Dropped.** "Not judged" for the state after `M6`. It was the fallback if
shipped programs went red; the shipped posts write the spindle word after the
tool change, and the touched suites stayed green.

**Not covered.** The Heidenhain reader (`klartext`) keeps its own state: a
`TOOL CALL` does not stop its spindle state. That reader is not in the two
checks' fanuc-family path that the issue names.

### One station budget for the watched feeds of a program

**Decided.** The watched feeds of a program share one budget of
`PROGRAM_STATIONS` (#6030). When it is spent, `RapidStockOut::spindle_spent`
names the first watched move that was not reached, and the report has one
note for it and each later one. The budget is separate from the budget of the
rapids.

**Why.** The first version gave each feed its own budget, so the cost had no
limit for the program. A shared budget with the rapids was dropped: a stopped
spindle would then change which rapids are judged.
