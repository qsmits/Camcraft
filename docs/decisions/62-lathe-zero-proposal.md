## #62 - The work zero that a lathe setup proposes

**Decided (provisional, 23 Dec, for the UI owner).** A lathe setup without a
placed work zero proposes the part's own axis at its front face. The Work zero
group shows the point and "Use this work zero". Nothing is placed, saved or
posted before the click, so no file format changes. The spindle law judges the
placed zero as before.

**Why.** At the model origin most parts are off the spindle, and the first
Facing of each new job was refused.

**Dropped.** To place it at once: a zero that nobody confirmed would read as a
stated one in the program and in a saved file.

**Cost to change later.** Small: one function (`proposed_zero`).
