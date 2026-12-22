## #7054 - The program row and the Program page (flow slice 28)

**Decided.** After a post the Browser shows one program row at the setups'
level, after the last setup: the file name, the post icon and the word
"Posted", or "Out of date" when the document's post stamp
(`State::post_stamp`, the stamp the post job already compares) moved since
the post. A click opens the Program page in Properties: the header, the band
("Posted · 696 lines · 12 min ago"), a find field, the listing and the footer
(Close, "Post again…"). The record is the viewer's own (`PostView::record`:
when it landed and the stamp), in memory only; a New or an Open drops it with the
viewer. The page and the G-code window share `PostView::line`; while the
page is open the window does not write it, and the view marks the page's line
with the window closed.

**The time.** The design shows the clock time ("14:32"). The UI crate has no
local time zone (chrono is only a build dependency; no new dependency in a
slice), and a UTC clock would read wrong at the machine, so the band says
how long ago the post landed, on the wasm-safe clock seam.

**Why.** Flow v1 2.8 and flow v2 4.4: the program is a thing of the job, with
a state word, not a floating window.

**Dropped, for now.** Group bands for each operation: the trace blocks name
records (tool, section, moves), not operations, so the listing is one plain
list. The position in the footer: `line_pos` is a world position, and a world
Z beside program text would read as program Z; the footer says the line only.
The "..." menu (Open folder, Copy path), the notice under the view, the
selection of the row after "Post…", the move-to-line map and a record that a
save keeps: later slices (46 and after).

**Cost to change.** Low: one view target, one Browser leaf, one module.
