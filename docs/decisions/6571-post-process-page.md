## #6571 - The Post process window is a page of the Post window (flow slice 27b)

**What was decided.** The body of the Post process window is the third
page of the Post window. Its picks are applied at once, as before. After
a pick ran, each field of the window's draft that still equals the
document before the pick takes the new value of the document; a field
that the user changed in the window keeps the user's value.

**Why.** One window for the post (flow v1 2.8). The draft must not undo a
pick at Apply, and must not drop a value that the user typed.

**Dropped.** Making the page's picks part of the draft (Apply/Cancel for
them too): the page's commands are shared with other callers, and the
change would touch the post option commands. Reloading the whole draft
after a pick: it drops typed values.

**Cost to change later.** Small: `post_dialog_tabs::process::merge`.
