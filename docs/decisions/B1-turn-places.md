## #B1 - Keep a picked hole with the part

**Decision.** When the part moves, carry the selected holes of the source
and the points that can follow it in the same undo step. Keep the order and
the subset the machinist chose. Refuse an operation whose places cannot be
carried safely until the machinist picks again. A new review of the same
places cannot clear that refusal.

**Why.** Regenerating with the old coordinates can drill in air beside the
blank. A fixture or a gouge check cannot prove the identity of a hole.
Detecting every hole again would also cut holes the machinist left out.

**Earlier jobs.** In a turned setup, flag places that miss the recognised
holes of the source when opening the project. Allow the machinist to confirm
the list or pick again. There is no previous placement in the file from
which to recover that choice. Keep the existing rules for drilling at
stated places in an unturned setup.

**Cost of changing later.** Supporting more kinds of picks requires a rule
for how each point and cutting direction follows the part, with undo,
save and post tests. Keeping the original hole identity across changes of
model geometry would require a persistent reference and a file migration.
