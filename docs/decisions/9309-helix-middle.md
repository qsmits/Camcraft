## #9309 - The middle of a full-circle helix that starts at the gauge line

- **Choice:** `settle` in the check lowers the middle point by half of the tool
  length, where only the start of the turn is a place of the spindle nose. The
  middle is then between the two tips.
- **Why:** the reader has the two Z numbers but not the tool length. The check
  has the length, and it already lowers the two ends there.
- **How the pair is found:** two moves of one line, both arcs in XY with one
  centre and one direction, and the stated middle between the two stated
  heights. The outer ends do not have to meet: cutter compensation can trim them.
- **Dropped:** a NOT JUDGED line for the move. The two ends are known, so the
  middle is known too.
- **More than one turn:** the reader refuses a `P` or an `L` word on an arc block
  by name. A test pins it.
- **Not in this change:** a full circle in G18 or G19 that starts at such a
  place. Z is in the plane of that circle, so its two tips are not one point. It
  has its own issue.
