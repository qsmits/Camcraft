## #9422 - Parallels stand against both jaw faces, for each type of vise

**Decided:** `accessory::fit_parallels` takes the two jaw faces from `vise_grip::jaws` and puts the pair in the middle between them. The spacing did not change, so each parallel stands against its own jaw. There is one rule for a vise with a fixed jaw and for a self-centering vise.

**Why:** The fit put the pair at half the jaw opening from the origin of the vise. The origin of a vise with a fixed jaw is on the face of that jaw, so this was correct there. The origin of a self-centering vise is the middle between the jaws. There the pair stood half the opening off: a clear drill was refused, and a drill into the real parallel posted.

**A vise with a fixed jaw:** The numbers are the same bits as before.

**Saved projects:** An open moves nothing. A pair that the old rule placed stays where it is, because the program cannot know if the user put it there on purpose. To put it right, delete the parallels and add them again with "under stock in vise". The second fit does not move the vise. Until then the check reads the pair at its old place.

**Considered and dropped:**

- Move an old pair at open, or with a note: a saved position is the word of the user, and the file does not say how the pair was placed.
- Put the pair under the faces of the stock and not against the jaws, and refuse a stock that does not stand between the jaws (the closed draft for #6129): new refusals are a different decision. With a vise that is fitted to the stock, both give the same place.

**Cost to change later:** One line in one function. No stored field and no project format changes.
