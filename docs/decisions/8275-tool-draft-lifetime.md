## #8275 - Unapplied tool edits (S6, S7)

Generation records operation results. It advances the version of current tool
drafts with the document, including the component stack. After other commands
the editor checks the stored tool and its numbers against the original form.
Always reading the tool again lost edits. Ignoring every change could put
old numbers back after Undo.

On Close or Quit, ask separately about the tool draft before asking about
unsaved document changes. Return to the editor for Apply or correction, or
explicitly discard only that edit. This also covers a parked tab and a new
tool in a blank document. Automatically applying a cutter change on Quit
would let an unfinished dimension through. Combining the questions later
would require handling an invalid draft and a cancelled save together.
