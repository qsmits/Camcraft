## #8275 - One Apply for the whole tool

**Decided:** The footer's Apply lands every draft as one undo step or none; leaving the editor does exactly the same. The commands that read or leave the document (Save, Post, exports, a generation, New, Open, another tab, Close, Quit) get the edits first too.

**The stick-out:** It follows the length of the tool in the form, longer and shorter, while the stored stick-out is equal to the stored length, and lands with it. A stick-out that was measured (typed now, or stored with another number) stays. It is never longer than the tool outside the holder: a shorter tool takes it down and the page says so, a longer one that is typed is refused. A look changes nothing, also in an older document that breaks this.

**Why:** A user picked a holder, pressed Apply and lost it. A holder that is stored higher than it stands makes the collision check pass too much.

**Closing:** The document that closes is the one that is asked, also in another tab, by the middle button or by a call from outside. A new tool that was typed keeps it open. A text that gives the same tool is no edit: the form is read again and the way out goes on.

**Files from More:** Export and Save to My tools are shut while an edit is not applied, with the reason of Duplicate beside them. They write the stored tool, and a file for a control must not have numbers that the page does not show. To apply the edits by itself was dropped: these entries change no document today, and a refused edit would stand between the user and a save dialog.

**Dropped:** A question at each close; an Apply for each section; a new stick-out as a proposal that only Apply stores: the two ways gave two documents.

**To change later:** `tool_library_dialog::leave` holds the rule of leaving, `state_stick_out` that of the stick-out, `state_tool_door` the list of commands.
