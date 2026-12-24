## #6130 - Jobber dimensions for the default parallel-shank drills

Use DIN 338 for the 21 DR- entries, including tapping and clearance sizes.
The old rounded three-diameter estimate gave the 5.5 mm drill just 16.5 mm
of flute and rejected holes that a jobber drill can reach.

Checked every diameter in the DIN 338 columns of both straight-shank tables,
using the range above the lower bound through the inclusive upper bound.
Both list overall first. Neither differs from the requested lengths.

- [Gühring, Straight shank twist drills, p. 1](https://www.guhring.com/media/support/DIN-338.pdf#page=1)
- [Hartner, Technical Handbook, Dimensions of straight shank twist drills, PDF p. 74](https://www.hartner.de/wp-content/uploads/prospekte/en/technisches-handbuch_en.pdf#page=74)

The catalog models a mounted tool. Assume a grip of max(20 mm, 2.5 × D)
on the cylindrical shank. All 21 have enough plain shank. Keep shank_d
equal to D and set shank_len to max(0, overall − flute − grip). For 5.5 mm
this leaves 93 − 57 − 20 = 16 mm exposed, with the holder 73 mm from the tip.
The grip is a setup assumption, outside DIN 338. Check actual projection
against the mounted tool. Using all the shank as free length would overstate
holder clearance. The four smallest drills now project less than before.

The 15 DRJ- rows have the same flute and count the whole shank as free: no
length is left to grip, and the holder is judged 20 to 30 mm too far off. No
list or search offers them for a new tool. The rows stay readable, because
the cutting data law recognises a saved tool by its shipped row.
Preserve cutting data, project copies and depth checks. Changing the grip convention later requires updating the catalog
and dimension tests and checking holder clearance again. Existing project
tools would still need an explicit edit.

A saved drill keeps its older flute and free shank. The cutting data law still
takes it for the shipped drill: it leaves those two lengths out for a drill,
as neither gives a speed or a feed. Every other number must equal the row, so
a drill whose speed or feed was typed stays the user's own. The answer is read
in one place, where the suggestion for the workpiece may give the numbers.
