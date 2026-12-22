## Flow slice 12e - a new operation starts on the part, not the stock outline

**Decided (provisional: owner decisions O1, O2, O3, O5 and O10 of the ops
proposal of 22 Dec, taken as recommended).** The ribbon quick-add and MCP
`add_operation` (a request with no `source` and no `params`) ask
`operation::propose_source` what a new operation cuts:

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
- Only with exactly one part in the document. With none or several, every kind
  keeps the source it had (the stock; a Contour waits for its picks, slice 12).
- An MCP request that states params authors its operation by hand and keeps
  the stock source unless it names one (as the Face heights rule of slice 12).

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
