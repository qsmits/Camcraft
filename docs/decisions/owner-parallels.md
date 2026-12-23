## Owner request - choose the parallels in the shop

Keep the set in My fixtures. Use version 4 for personal rows, even an
intentionally empty set, or a saved setup that keeps a physical pair.
An older reader must refuse a version it cannot preserve. The existing
fixture lock covers a fresh read, comparison with the rows the editor
showed and atomic replacement. A stale editor cannot erase another
window's changes. Unrelated fixture edits can still succeed. Using a
separate preferences file would lose this protection.

Until the first save, show the 14 requested workshop sizes at 8 mm thick.
They are suggestions. Store lengths in mm and convert for display. A blank
length means the built-in pair's 6 in (152.4 mm). Preserve the order of
equal heights so a typed match can use the first suitable pair if two are
equally close. The UI accepts a difference of 0.01 mm, at full precision.
MCP checks two explicit dimensions for agreement within 0.000001 mm to
allow floating-point arithmetic only.

Store the full dimensions and a flag on the fixture. The document must
still describe the same steel when the user edits the library or opens
the file on another machine. A fixed pair keeps its height when reused on
new stock. Older saved setups and setups made by typing an unmatched
projection keep their above-jaws target when reused. Missing flags read
as false. Changing the saved distinction later would need migration for
both projects and setup entries.

Measure the stock where it bears on the pair. A physical pair may leave
the stock top below the jaws. Its grip must reach at least the existing
1 mm edge threshold in the vise check. This threshold alone says nothing
about clearance for a cut. Keep the existing mesh, seat and collision
checks. If the stock bottom or width moves, show the actual projection
and leave the explicit reseat and any post hold in place. Silently moving
fixtures on every stock edit would bypass the user's choice of seat.
