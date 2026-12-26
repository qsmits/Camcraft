## #7636 - Choose between cutters that share a name (B6)

Compare the selected library entry with the project tool, including the
holder, cutter profile and component stack. When they differ, show both
columns before accepting a choice. Use the existing tool only when its type
fits the operation. Give a library copy its own free name and number and
keep the existing machine speed and holder checks. A document change while
choosing requires a fresh pick.

Reusing a name alone could put a different cutter on the operation. Replacing
the project tool would also change other operations. The comparison
is one table (`library_diff`), so a new cutting value needs a label in one place.
No project format change is needed.

The library's side is the tool as it would land, for My tools and for a shipped
tool, from the code that lands it (`State::as_it_lands`): the held speed, the
default holder and the row of the material. Lengths read in the unit of the
document; two that read the same there are shown as they are stored.
