## #788 - Workholding: the part turns in the vise, Locate says what to pick, the stock rises on parallels (owner test, 22 Dec)

**Decided.** (1) A vise's row has "Turn the part 90°": the existing part
turn (`TurnPart`, a quarter turn about Z at the part centre; the stock that
follows the part turns with it) and, in the same undo step, every built-in
vise of the setup closes on the turned stock as it stands
(`commands::vise_refit`). Any quarter turn of the part about Z from the
Setups page refits the vises the same way; a vise that cannot hold the
turned stock refuses the turn by name. The vise dialog says that 0 is the
usual placement (jaws along X, fixed jaw at the back) and that the part
turns, not the vise. (2) The Locate form's first line says what to pick;
Who moves, the offset and the turn wait for the first mate; the line under
the grey Apply says what it waits for. (3) The vise row has "Stock above
the jaws" with "Raise on parallels" (the existing parallels fit, one
`InsertAccessory`); a Face whose Cut Z reaches the jaw top says so under its
Cut Z at once.

**Why.** The owner's test of 32090f3c85: he turned the vise to fit the part,
could not apply the Locate fields, and did not find the parallels fit.

**Dropped.** An Advanced fold for the yaw row of the vise dialog: the kit
has no plain disclosure row yet (kit gap, flow v2 6.2); a hint stands under
the row instead. Changing the default yaw: it was already 0.

**Cost to change later.** Small: the refit is one function, the rows are
two small modules.
