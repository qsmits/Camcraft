## #owner-keys - Keep deletion with the visible selection

**Decision.** Capture keyboard ownership once before the shell dispatches
shortcuts. Save and Quit stay available. The top window gets its own keys
and its focused editor's local history. A library handles Delete and
Backspace through the selected item's Remove action.

**Why.** An open library can own the keyboard even when none of its text
fields has focus. Testing only for typing lets a key delete the selection
behind it. Checking only Delete would leave the other editing, navigation
and view shortcuts exposed.

**Document deletion.** Keep operations and their picks when a model goes
away so the user can repair them or undo the deletion. Count affected
operations across setups before asking. A setup cannot leave operations
orphaned, so its question explicitly names the operations that will go
with it. Delete those operations and the setup in one reversible step,
rolling back on refusal. Pause, Home and pattern folders go the same way.
Name each setup that takes over the stock too: its operations go stale, also
when the deleted setup is empty. A setup that cannot go (the only one, one
that another is placed relative to, one with a DXF profile) says why and what
to do at once, never after a question. Preserve the exact model placement and any
copied-stock post hold through Undo.

**Why.** Rebuilding the operations would lose their previous paths and
picks. Even normalizing a rotation again can change its path stamp. Tie
the message's Undo to the original history revision and status message,
because a generic Undo could take back a later edit.

**Cost of changing later.** Allowing document history in a window would
require the window to show the affected changes and tests for each new
exception. Removing operations with a model would require an explicit
list in the question and grouped snapshots for all affected setups.
