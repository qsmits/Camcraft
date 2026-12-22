## Flow slice 12e - a new operation starts on the part, not the stock outline

**Decided (provisional: owner decisions O1, O2, O3, O5 and O10 of the ops
proposal of 22 Dec, taken as recommended).** The ribbon quick-add and MCP
`add_operation` with `"source": "auto"` ask `operation::propose_source` what a
new operation cuts:

- Face: the stock, as before (slice 12c owns it).
- 2D Pocket, 2D Adaptive, 2D Offset: the first pocket of the part (deepest
  first, `recognize::pockets_of`) that the tool fits (both sides of its floor
  wider than the tool), as a pick of its floor; Top and Bottom from the floor
  pick (Adaptive no longer needs them set by hand).
- Slot: the first recognised slot at least as wide as the tool, as pocket
  detection makes it (its ends and width, fixed depths).
- Circular: the first closed round pocket wider than the tool, as a pick of its
  floor (the circle comes from the pick, no typed centre or radius).
- Drill: the holes of the part that fit the tool (a drill or reamer of their
  diameter within 0.05, a tap whose tap drill or size matches, a spot or centre
  drill every hole), Tap cycle for a tap. None fits: the stock source as before,
  with its "no holes" refusal.
- 3D Pocket: the whole part; 3D Finish, 2D Chamfer, Deburr: the whole part.
- A pocket, slot or circle the part does not offer: no source and no fixed
  coordinates; generation refuses with one line on the Source row that says
  what to pick ("no slot is picked yet: pick the floor or the walls of the
  slot"). The same holds when the last pick of such an operation is removed.
- E3 / O10: a pocket from detection and a 3D Pocket start at the stock top when
  the stock stands over the part, so the skin above is cut in the same steps.
- The ribbon's New picks the newest fitting tool with which the part offers
  the kind its geometry (`proposed_tool`), else the newest fitting tool as
  before: a new Pocket takes the end mill that fits the pocket, not a wider
  surfacing cutter added later; a new Drill the drill of the holes.
- Only with exactly one part in the document. With none or several, every kind
  keeps the source it had (the stock; a Contour waits for its picks, slice 12).
- MCP `add_operation` with no source keeps the stock, as before: about thirty
  pins create an operation that way and then pick or type its place; moving
  the MCP default to "auto" needs each of them read, and is left for the
  ui/flow-v1 builder or the owner (#6882 wants one chain for both doors).

**Not done in this slice (remain).** Contour = the outside outline of the part
(O4): it still waits for its picks; no source picks only the outer ring today.
Probe (fixed target point) and the Trace, Engrave, V-Carve, Bore, Thread and
multi-axis kinds keep their sources. E3 for the kinds not named above. C5 ("an
operation that removes nothing is Review", MCP `generate` reporting the state):
not built.

**Saved projects.** Nothing runs on load. A saved 2D Pocket, Adaptive, Offset,
Slot or Circular whose source is an empty pick list (the door refused that
before) now gets the "pick" refusal instead of the generic one. No generator
changed for stored parameters: `GENERATOR_OUTPUT_VERSION` is not bumped.

**Dropped.** Making every pocket of the part one operation with ticks (O3's list):
one pocket per operation, as detection creates them today. Taking the stock
for a kind that finds nothing on a part (it cut the band around the part or
fixed coordinates into the part, the audit's C1 and C2).
