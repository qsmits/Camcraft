## #8660 - After Undo the tool editor shows the stick-out that the tool has

**Decided.** When the holder in the draft is the one on the tool, the draft takes its
gauge length and stick-out from the document. A holder that is picked and not applied
stays in the draft with its numbers, as #8275 wants.

- **Why:** the draft kept the undone number and offered it again as an unapplied change.
  The collision check reads that number.
- **Dropped:** to clear the whole draft on Undo. It would also lose a pick that was never
  applied.

**Cost to change later:** one condition in `sync_tool_profile_ui`.
