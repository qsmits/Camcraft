## #535 - The Wire Contour page on the page skeleton (flow slice 52a)

**What was decided.**
1. The Wire Contour leaves the tab page for the fold-group page, with the
   wire set: Tool, Geometry, Passes, Tabs, Entry and exit, Taper, Accuracy
   and output. Tabs and Taper are two new groups (plan-B sections 7 and 8,
   as Accuracy is 6). No Heights group: the part's top and bottom are
   reference planes under Taper (provisional owner answer Q4, D20). The
   group of the lead keeps its title "Entry and exit" (Q9).
2. Rows, moved and not rewritten: Tool = the wire (no spindle, feed or
   coolant); Geometry = Source, the picks, Side, the start hole; Passes =
   the main condition, the skims, and the burnout behind "Advanced";
   Tabs = hold with tabs, count, width, positions, the cut-off condition,
   "Freed piece captured", the two Agie open-cut statements, and a
   read-only "Cut off · after the main cut"; Entry and exit = the arc lead,
   the closing overlap, the run-out clearance, the exit; Taper = Vertical
   or Angle, Part top, Part bottom, the 4-axis block; Accuracy = the
   compensation, the sharp inside corners, the 4-axis verify tolerance.
3. Every control names the field of the project file it edits, so a
   field mark from the Issues card lands on its group. A height keeps its
   row key; its group is the page's own (Taper on a wire cut).
4. The "open Heights" note opens the group of the planes, which is Taper
   on a wire cut.

**Why.** Frame 24 of flow v2 and the plan of slice 52. The Agie
statements are about what holds the two pieces, as the capture is, so
they stand with it. The verify tolerance belongs to the output check, so
it is on Accuracy as the plan says, shown only with the 4-axis cut.

**Considered and dropped.** A Heights group with the two planes (Q4 says
no). A taper field that reads 0 for vertical (the segmented choice says
it in a word; "Angle" starts at 1°, a small relief).

**Cost to change later.** Low: the groups are one static table
(`op_page/table_kinds_wire.rs`); moving a row is a move between the
`wire_page*.rs` files.

**Delta (final review S11): the threading note names the real place.** A
closed cut whose start stands outside the stock (a punch started from
the stock's edge) is streamed with `WireThreadOutside`; the generic ISO,
Sodick (Mark 21 and LN2W) and Brother posts then write "THREAD THE WIRE
OUTSIDE THE STOCK AT X.. Y.." at the manual stop instead of "AT THE
START HOLE". A start inside the stock keeps the start-hole words; an
open run keeps its run-in words. G-EDM already names the point; the Agie
job carries the threading point as its start position (no operator
words). Goldens change only where a start outside the stock was posted.
