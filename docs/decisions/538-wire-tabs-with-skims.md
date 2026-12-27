## #538 - A die is cut with tabs and skims together

**What was decided.**

1. A die takes tabs and skims in one Wire Contour. The order is: the main cut
   with its tabs, a stop, the tab cut-off, a second stop where the slug is taken
   out, then each skim as a full lap without tabs.
2. The hold of the slug is judged as for the same die without skims, on the path
   before the first skim. A skim is cut when the slug is out, so its kerf counts
   for no hold. Each skim is judged at its own offset.
3. A punch and an open run stay refused with both. A punch comes off its tabs at
   the cut-off, so its skims must come before it, round the tabs, and the wire
   would burn on its way back over the finished surface.
4. The skims are a section of their own in the stream, with `WireSkimSection`
   before it. The Generic ISO and Sodick Mark 21 posts open a section on a skim.
   The other wire posts of CamCraft refuse it by name.
5. A tabbed cut that the wire laws accept is judged one more time with the holes
   of the earlier drillings out of the plate. That judgement can only refuse.
6. With stated tab places the tab count is the number of places. The command
   refuses another count; before, only Generate did.

**Why.** A die is roughed with tabs and then skimmed to size. Before, the user
had to make two operations or give up the tabs.

**Dropped.** A new law for the least steel at a neck beside a tab. The least tab
width is the wire diameter (#8678); the measured steel at the edge of the plate
is a separate decision there.

**Cost to change later.** One function that splits the path, one that lays out
the sections, and one parameter of the stream.

## #535 - The page of a Wire Contour

**What was decided.** The Wire Contour is on the page with fold groups: Tool,
Geometry, Passes, Tabs, Entry and exit, Taper, Accuracy and output. It has no
Heights group: the top and the bottom of the part are reference planes under
Taper. The passes are one table with the condition and the offset of each cut.
"Hold with tabs" starts from a rule (one tab, a tenth of the thickness from 1 to
5 mm, a place on a long side). The page writes a number only at a choice of the
user. At the choice of the profile or the side, the one start hole of the setup on
the threading side goes in, or for a punch without one a start beside the plate.

**Dropped.** A start hole that is taken while the page is drawn: it would change
an operation that the user only looks at.

**Cost to change later.** One table of groups and one file for each group.
