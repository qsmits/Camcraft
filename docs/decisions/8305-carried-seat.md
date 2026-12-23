## #8305 - Workholding of a later setup stands at the machined stock

**Decided:**

1. **One reader for each fit.** `held_stock::held` gives the body that the setups before it leave, and
   `held_stock::box_to_hold` its box. The vise, the parallels, the mod vise and the chuck read it. Before,
   each of them read the setup's own copy of the raw block. *Cost to change:* one module.
2. **Not known is refused, never replaced by the raw block.** The refusal names the operation that has no
   current toolpath. Only the operations ahead of the setup count, so an open operation in the setup itself does
   not stop a fit. *Dropped:* a fit to the raw block with a warning, because the fixture check then judges steel
   in the wrong place.
3. **The jaws close on the section between them**, from the seat to the jaw top and as wide as the jaws. A wider
   shoulder above the jaws does not open them. A cut that ends exactly on the far face leaves a film of no
   height; it is no material here.
4. **A part whose weight is not over its lowest face is refused**, because it tips and its place is not known.
   Parallels need the same height over both bars. The way out is a placement by position.
5. **A vise that stands at the raw block holds the post** (gate kind `carried_fixture`), only when it stands
   exactly where the raw block ended and the machined stock is past that place. Every other gap is a warning:
   a part can be held high on supports that nobody modelled. *Dropped:* to refuse each gap, because that refuses
   jobs that are correct.
6. **Nothing moves by itself.** An older project opens unchanged. `SeatFixture` (Issues: "Seat on the stock",
   MCP: `seat_fixture`) moves the vise, its parallels, a chuck, or a plate with its mod vise, in one undo step.
   The parallels keep their height: they are real bars.
7. **A setup with its own stock is not changed.** It is fitted to the block that the user stated for it.
