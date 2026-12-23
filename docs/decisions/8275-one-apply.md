## #8275 - One Apply for the whole tool

**Decided:** The footer's Apply lands every draft as one undo step or none; leaving the editor applies too. A stick-out that only follows a new tool length is a proposal: Apply stores it, leaving does not.

**Why:** A user picked a holder, pressed Apply and lost it.

**Dropped:** A question at each close; an Apply for each section.

**To change later:** `tool_library_dialog::leave` holds the whole rule.
