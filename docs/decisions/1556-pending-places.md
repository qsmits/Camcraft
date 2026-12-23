## #1556 - Keep pending places with the part (Part turn 1)

**Decision.** Remember how the part lay when the operation page read it.
Before merging the page with a changed operation, carry the original and
edited places into the new position using the same rules as a stored
operation. This applies to queued edits too. Keep pending numbers such as
feed. If a place cannot follow safely, drop that pending choice and tell
the machinist on the status line.

**Why.** Undo can turn the part under an open page. An old list can then
drill outside the blank or name a different bore on a symmetric plate.
Even an unchanged set of hole centres cannot establish identity.

**Alternatives.** Applying the page before Undo would add a history step
and undo the edit instead of the turn. Dropping every edit would lose
unrelated numbers. A second set of movement rules in the UI would drift
from the rules for the document.

**Cost.** Each pending page needs its original position and enough
information to recognise its holes. Changing how the UI keeps that
information later requires checking the open page, command queue,
clipboard and history together. The project file does not store drafts.
