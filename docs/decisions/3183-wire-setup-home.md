## #3183 - The Setup home of a wire EDM machine (flow slice 51a)

**What was decided.**
1. A wire EDM setup gets its own group set on the Setup home (`WIRE`), in
   the same five places as a milling setup: Machine, Stock, Work zero,
   Tools, Workholding.
2. Stock speaks of a plate: the shape choice reads "Plate · Round · Solid"
   over the same stock shapes (box, cylinder, from model), the fixed-size
   rows read "Length X", "Width Y", "Thickness", and the result line reads
   "= 120 × 80 × 20 mm". Around the model a plate is one row, Thickness:
   the stock's height, the room added on top only (provisional owner
   answer Q3). A thickness under the part's height is refused by name in
   the status line, never clamped.
3. The start holes are counted, not stored: the row "Start holes 2 · from
   the operations" counts the Start picks of the setup's Wire Contours, a
   point that two operations share once. The store and a Pick button are
   slice 51b (provisional owner answer Q1/D24).
4. Tools shows the wire of the setup's Wire Contours with its diameter and
   material ("2 wires" and a line each when they differ), then the machine
   file's EDM conditions as a kit table Condition · Role · Gap · Offset.
   The offset is the wire radius plus the gap, the radius from the
   condition's own wire when it states one, else from the setup's one
   wire. A condition without a gap reads "not stated"; a gap without any
   wire reads "no wire" in the offset cell.
5. The Wire row is read-only in this slice. Changing it (re-tool every Wire
   Contour of the setup in one undo step, provisional owner answer Q2)
   needs a command that does not exist yet.
6. Summaries: Stock "plate 120 × 80 × 20 · 1 start hole"; Tools
   "EDM-W025 · 3 conditions"; Workholding "2 clamps".

**Why.** A wire machinist thinks of a plate, its thickness and its start
holes, and of the condition table of the control, not of a tool library.
The offset that a condition cuts at is the number that decides the part's
size; showing it beside the gap lets the user check it against the
control. Counting the holes from the operations needs no file change, so
the page can ship before the store does.

**Dropped.** A second stock model for plates (the same shapes carry it);
a Pick button before the store exists; a dropdown for the wire that would
look editable and do nothing.

**Cost to change later.** Words and one group table; the count gives way
to the stored start holes in 51b.

## Slice 51c (and the 51a fixes): what the wire Setup home does

**Decided.**
1. *A refused plate thickness stands at its field and in Issues* (Q3): the
   field keeps what was typed with the kit's warning outline and one line;
   an Issues row whose fix opens the Stock group at the field and marks it
   (a new `Fix::SetupField`, the field-mark mechanism of the operation
   pages pumped by the Setup home). The refusal is view state, never a
   document edit. *Dropped:* a clamp to the least thickness (a silent
   change of what was typed).
2. *Pick start holes* (Q1/D24): a click on a hole's edge or wall stores the
   recognised hole's centre (the Drill page's rule), a flat level face the
   clicked point; each pick one `SetStartHoles`. The row merges the stored
   holes with the contours' own Start picks, each point once. The
   diameters are read once for each document edit. *Dropped:* "Start hole
   n" in the Wire Contour's Geometry group (left for slice 52a, which
   rebuilds that page), and a diameter in the store (recognition answers
   it; the store's shape is the coordinator's).
3. *The wire of the setup* (Q2): a dropdown of the document's wires that
   fit the machine; a confirm lists each contour's wire and offset before
   Apply; one `RetoolSetupWire` undo step over each contour's own tool
   door; refused by the contour's name when its condition states another
   wire. *Dropped:* the library's wires in the list (they need an AddTool
   in the same step; later), and a re-tool without a confirm.

**Cost to change later.** View state and two commands; no file key.
