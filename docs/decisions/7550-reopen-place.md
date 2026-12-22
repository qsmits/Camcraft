## #7550 - A project opens at the row and the view of its save (flow slice 30b)

**What was decided.** Save keeps the selected row and the orbit of the
view for that project path in `places.json` beside the user's
preferences (the newest 20 projects). Open goes there when the place
still fits the document; else the project opens as before.

**Why.** It is view state of one user: in the project file it would
travel with a shared job, and a look would make the document unsaved or
change its file on each save of a view.

**Dropped.** A key in the project file (format change, a shared view);
keeping the place at every selection (a write per click).

**Cost to change later.** Small: `state_reopen_place.rs`.
