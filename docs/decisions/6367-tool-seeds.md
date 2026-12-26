## Flow slice 12d - a new operation takes its numbers from the tool

**Decided (provisional: owner decisions O6, O7 and O17 of the ops proposal of
22 Dec, taken as recommended).** A new operation no longer starts at the fixed
feed 1200, plunge 300, stepover 3.0, depth 5.0, lead 8 mm and helix 1.0. The one
seed chain of a new operation (`seed_for_tool`, #6882: the ribbon quick-add,
MCP `add_operation`, pocket and hole detection, the sketch recipes) asks the
tool (`operation::tool_seed`):

- Feed: the tool's cutting-data row that names the material in force, else the
  tool's own feed. Plunge feed: a quarter of that feed (the share 300/1200 that
  every kind had). Drill and Thread keep the tool's rated feed (#2598). Speed:
  unchanged, an operation states no speed and runs the tool's own (the tool's
  rpm follows the material rows already).
- Stepover: 50 % of the diameter for Pocket, Offset, 3D Pocket,
  Circular, Slot, Rotary Offset and Multi-Axis Rough.
- Depth per pass: a held side load (Adaptive, Trochoidal slot) one diameter;
  full width (Contour, Pocket, Offset, 3D Pocket, Circular, Slot, Trace, Engrave,
  V-Carve, Bore, Rotary Offset, Multi-Axis Rough) half the diameter; each at most
  the flute length.
- Lead (Contour): an arc of 50 % of the diameter, in place of the 8 mm line.
- Helix: the pocket family's 0.2 x diameter now also for Contour, Circular and
  Slot.
- Peck (Drill with a twist drill): one diameter, in place of the Auto 3 x D of a
  chip-break peck. A tap, a spot drill and the other tools keep Auto.
- Contour takes half a diameter a level and 2D Adaptive a fifth of the diameter
  as its stepover (24 Dec, the user: common practice). A Contour does not know
  its side load, and in a fresh block it cuts full width, so it gets the depth
  of a slot; an Adaptive holds its side load, so it goes deep and narrow.
- A row of the tool's cutting data that states a stepdown or a stepover still
  wins over these shares (#890).
- Face keeps 3 mm wide and 0.5 mm deep; a cutter under 6 mm starts at half its
  diameter wide, because the planner refuses rows wider than the cutter.
- A size of the part (the width of a chamfer or a broken edge, the slot of a
  Trochoidal slot) is no step: it stays a fixed start value, and a cutter that is
  too small for it is refused by name.

**Tool change (O7).** Without a driver field in the parameters, a tool change
(`EditOperationLinks` and the page's draft, through `retargeted_params`) moves a
number only while it is still exactly what the old tool proposed; a number that
differs is a typed one and stays. So the percentages follow a tool change, and
the operation file format does not change.

**Saved projects.** Nothing runs on load and no generator changed: the same
stored parameters give the same path. `GENERATOR_OUTPUT_VERSION` is not bumped,
and no golden output changes (no golden is made through the seed chain).

**Dropped.** Percent drivers stored in the parameters (a new field in every
kind, a file format change and a page change; the "still the proposal" rule
gives the same behaviour for the common case). Changing the Auto peck law in the
motion crate (it would move the path of every saved Drill with peck 0 and need
a version bump). An arc lead that shrinks to the room (E4).

**Cost to change later.** The shares are constants at the top of
`operation/tool_seed.rs`. Drivers can replace the "still the proposal" rule
without touching the seeds.
