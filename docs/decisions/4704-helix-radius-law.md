## #4704 - one helix-radius law for every helix entry

**What was decided.** A new function `camcraft_motion::entry::helix_radius_refusal`
holds the one rule. It reads the radius only when the entry or the level
transition is `Helix`. It refuses a radius that is zero, negative or not
finite. With a cap, it also refuses a radius larger than the cap. Pocket,
Circular, Bore, Slot, Contour and the 3-D Pocket now call it in their
`validate` functions. The kernels refuse when the parameters are made, not
in the generator.

- Pocket, 3-D Pocket and Circular use the cap: the tool radius (their
  earlier law, unchanged).
- Bore, Slot and Contour use no cap (positivity only). Their ladders
  certify the fit for each level against the room, and a radius that does
  not fit goes down the entry ladder to the centre-cutting refusal.

**Why.** A helix of radius 0 is an axial plunge. Circular accepted 0, and
Bore read the radius only for a helix transition, not for a helix entry. A
tool that is not centre-cutting then fed straight down into solid with no
refusal (Prime Directive).

**Considered and dropped.**
- A tool-radius cap for Bore. The app passes a fixed helix radius of 1.0
  mm to Bore (it has no user field). A cap would refuse a helix Bore with
  a tool under 2 mm diameter, which works today and is not unsafe: the
  ring at that level cuts the small core that the helix leaves. Clamping
  the app value would change posted G-code. Neither is needed for this
  defect.
- An app-side change. The app's `is_sane` already asks `helix_radius > 0`
  for Pocket, Circular and the other kinds that carry the field. Bore has
  no field. So the gap was only in the kernel, which other callers
  (tests, recipes, MCP through the app) reach.

**Cost to change later.** One function. A new cap or a new kind is one
call site.
