## #339 - A zero-point system is a library item that the user defines

**Decided (workholding slice 42j).** The Workholding library has the group
"Zero-point systems". A system states a pattern (one stud with a key, or
studs on a grid), the stud diameter, the clamping height, the datum, the
turns that the locating permits and an optional body. New… > "Zero-point
system…" opens its editor. A vise, a plate, an accessory or an own shape can
state the system that it fits; it keeps a copy of the figures.

- Why a library item and not a list in the code: there are many systems and
  each shop has its own. CamCraft ships three patterns named by their
  geometry ("One stud + key", "Two studs", "Four studs, square") with round
  figures of our own. No name, figure or model of a maker is in them.
- Why a copy of the figures: a library file goes to another shop without the
  system. When the library's system changes later, the card of the item says
  which figure is different.
- Two systems agree by the count, the spacing (0.05 mm, the limit that a pin
  pair has), the stud diameter and the clamping height. The name does not
  decide. The turns, the datum and the body do not decide either: they say
  where an item goes, not if it goes on.
- A stud grid permits only the turns that bring it onto itself (1 or 2; 4 for
  a square one). A key permits 1 to 360 positions.
- The library file says version 3 when it holds a system, a shank holder or
  an entry that states the system it fits, because a reader of version 2 does
  not know the kinds and would drop the key in silence. A file without them
  keeps the version it had, so an older CamCraft goes on reading it. The
  version 1 file is kept beside it.
- Not in it: nothing places a fixture by a system and nothing takes a work
  zero from it. That needs receivers on the machine (slices 42f to 42i) and
  the owner's answers. The card and the editor say so. The body is not a
  collision body yet for the same reason.
- Dropped: a system in the machine file only (a pallet moves between
  machines); a spacing in one direction only (a rectangle needs two).
- Cost to change: a new figure of a system is one optional key of the file.
