## #383 - Check machine files before saving or removing them (S8)

Save and Save As check the file text under the same lock as Remove. The
editor keeps a changed draft and offers to reopen the file or save a new
copy. A replacement of another file uses the contents seen when asking.
Export uses a free name because its file picker shows no machine details.

A name and a timestamp cannot establish that the spindle limit is still
the one shown. Keeping the original text also catches edits to fields
the editor cannot display. Allowing a merge later would require a view
of both definitions and validation of the combined machine.
