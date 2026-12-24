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
5. **One rule for placed steel: the geometry as it stands.** In a setup that takes over stock, what carries the
   part is the top of the parallels that stand on the vise floor, else the floor. A gap over it, steel past it, a
   jaw that does not touch within 0.02 mm, parallels off the floor, a tilted vise or a stock that cannot be read
   hold the post (gate kind `carried_fixture`). *Dropped:* a match with the raw block. It let the same crash
   through when the vise was moved by a hair, or when the earlier setup was cut deeper after a correct fit.
   *Dropped:* a warning for those cases, because the program is unsafe then.
6. **The user can say that the part hangs in the jaws** (parallels taken out). The word is stored on the fixture
   as an optional key (`hangs`) with the setup, the stock, the jaws, the parallels and the poses. A change of one
   number ends it. It covers the height only, never a jaw that does not touch. No file version step: an older
   build ignores the key and has no such hold.
7. **The piece with the part is held.** A frame that is cut free is not in the next vise. When the piece cannot
   be told (two parts in two pieces, a part over two pieces, no part), the fit is refused and the post is held. A
   frame on tabs is one piece with the part. The #321 check still reads the whole stock, so a jaw that stands
   where the loose frame was is refused; the way out is a stock of the setup's own.
8. **One function says who carries the part** (`seat_check_carriers::who_carries`). Shown to carry it: a vise, a chuck
   or a mod vise that has it, a plate, a block, parallels or a nest floor that touch it from below, and what one of
   these stands on. A mesh or a step block with steel right under the part can carry it, at a height that nobody
   knows: that is a warning which names each lower plate and its gap. Nothing else excuses a low plate: not a clamp, a
   stop, a plain soft jaw or a fixture beside the part. With nothing shown to carry the part, the post is held.
   A shank holder is shown to carry the part only where the end of its shank touches it. One with a gap or beside the
   part excuses nothing.
   *Dropped:* to let any unknown fixture end the hold, because a normal clamp then hid a plate that was too low.
   A mesh that cannot be read (it is open) may have steel there: a warning, never the proof and never the fault.
   In a vise with soft jaws both sides are judged: the face of a soft jaw, the wall of its nest with twice the
   clearance as play, and the bare jaw of the vise on a side that has no soft jaw. A block between the jaws lifts the
   part as parallels do. "Seat on the stock" lifts a plate or a block by what was cut off under the part or by 10 mm at
   most. A larger gap means that a fixture is missing, so no move is offered.
   **Limit:** a gap between a carrier and what is under it, and whether the part tips on the carriers that touch, are
   not judged. Both give a warning in the Issues and in the post. The rule for them is #8329. *Why split:* the size of
   this change.
9. **A spare vise is a note.** It has no stock over its jaw opening at any height. It goes up with the vise that
   holds the part. **An imported fixture is a warning:** nothing says where its seat is.
10. **Nothing moves by itself.** An older project opens unchanged. `SeatFixture` (Issues: "Seat on the stock",
   MCP: `seat_fixture`) moves the vise, its parallels, a chuck, or a plate with its mod vise, in one undo step.
   The parallels keep their height: they are real bars.
11. **Each setup of a mill is judged by the same law.** A setup with its own stock is judged against that stock as it
   is. A vise that fitted once is held when the stock changes, with the same two answers. Nothing follows the stock by
   itself. What cannot be judged there (a chuck on a rotary axis, a stock with no exact faces) is a warning, not a hold:
   those are normal jobs. A lathe setup is not judged. An
   imported fixture is named there only when it has steel under the stock: a clamp beside the part carries nothing. A
   shank holder is judged on each machine and without a stock too, and a tilted one is held: the part is bolted to it.
12. **Exact faces only.** The rule reads faces to 0.02 mm. A stock body that knows its side faces to a grid cell only
   (the field engine, which no release build uses, or an open stock mesh) is refused by name, with the cell size.
   *Dropped:* to widen the tolerance to a cell, because a real gap of that size would then pass.
13. **An uncut stock is its real body.** When no operation cut the taken-over stock yet, a bar is read round and a model
   stock with its own shape. *Dropped:* the box round the stock, because a block in the corner of that box touched
   nothing and still counted. A part that touches its carriers in a line only (a bar that lies on a plate) is a
   warning by name, not a hold: it needs a vise or a V-block. A vise that grips the bar has no such line. The turn into
   the setup must be square; otherwise the stock is not known and the fit is refused. **Limit:** a lying bar that an earlier setup
   cut has no exact round sides in the simulation (#8363). A fit to it is refused by name, and a placed vise is
   judged to one grid cell (point 14).
14. **What cannot be judged can be checked by eye.** The word "I checked the seat" (MCP: `seat_fixture` with `hangs`)
   answers "the document cannot know", never "the document says no". It is offered for an imported fixture, and for
   steel that fits a stock with no exact sides within one grid cell. What is further off is measured and held with its
   number. One word answers one cause: a plate that is lower than the part under an imported vise has its own line and
   its own word. The word uses the same key as the word that a part hangs. It stands for this stock with all that cut
   it, for the parts, and for each fixture with its place, sizes and mesh. A change of one of them asks again.
   *Dropped:* a word with no end, because the same vise is used for the next job; and no number for a stock that is
   known to one cell, because a vise at the raw bar then read as a right one.
15. **Steel in the stock is held, whatever else carries the part.** A carrier that reaches into the part has its own hold.
   In a setup with its own stock, each fixture without jaws is scanned as the #321 check scans a taken-over stock.
16. **A word for a height needs jaws that touch now.** The grip is measured where the chuck, the mod vise or the soft jaws
   stand, not where they would go. The key of the word has every size of each fixture.
17. **A fixture is its outline in its own frame.** The box round a turned plate reaches past the plate, so it carried a
   part that was not over it, and it made another holder a spare one.
18. **One state of the document is judged once.** The gate, the warnings, the Issues and MCP share the answer. An uncut
   stock is read from its own surface, because a grid that is fine enough for every face costs a second.
19. **Contact and interference are judged at the real bodies.** Each jaw of a chuck is read in its own direction and each
   block of a mod vise over its own width: a square block is as wide as a three-jaw chuck in X and Y, and a jaw stood
   in its corner. In a stock that no operation cut yet, each body of a fixture is judged at its place, also the jaws of
   a vise that is called spare. *Dropped:* the rectangle round a section, and the box round a fixture.
20. **A known mesh error is the allowance.** A fixture that was imported with a known error can stand that much deeper
   before it is held. Where nobody knows the error, or the mesh is open and the scan needs a closed one, the check says
   "not checked" and gives no depth. The flats of a round model under a jaw are a warning up to the figure that a chuck
   takes as round. **Limit:** the #321 check of a stock that was cut still judges a fixture with a known error by its box.
21. **The kept answer has each input in its key**: also how exact a mesh is, and the kind of the machine where no setup
   is declared. A test changes the inputs in turn and compares with a fresh judgement.
22. **One box round several blanks.** The document does not say if a box stock is one block or only the size round two
   blanks on the table: a fitted box is saved as a typed one. A clamp in the gap, clear of two or more separate parts,
   is held, and "I checked the seat" answers it until the stock, a part or the fixture changes. A stock from a model of
   the blanks needs no answer. With one part, or with steel against a part, there is no such answer. *Dropped:* to let
   the post write with a warning, because the steel is really in the blank when the box is one block.
23. **A hold by the box says so and names the way out.** The #321 check judges a fixture with a known mesh error by the box
   round it, so a right imported vise is refused. The refusal says that, with the error, and what helps: a larger STEP
   facet budget where that makes the mesh finer, else a finer export or an STL. The Issues row opens the import detail
   of the fixture. No verdict is changed here.
24. **A film gives the stock no size.** A contour that ends exactly on the bottom of the stock leaves columns of no height
   round the part. The seat rules did not count them, but the box of the incoming stock (page, setup sheet, MCP) did. Both
   use one number now: 0.02 mm. It is over the rounding of a carried height and under each floor that a program leaves on
   purpose. *Dropped:* 0.05 mm, because the seat rules would then pass a gap that they hold now. A tool, a holder and a
   rapid are judged against each column as before. A real thin floor counts. When the jaws hold less than
   1 mm of steel and the part stands more than 0.5 mm behind it, the seat check warns with both numbers. It is a warning
   and no hold, because the seat rules ask no least grip height of any vise. The 3D view leaves a film out too.
25. **A vise that holds nothing is spare only beside another holder.** When it is the only workholding of the setup, it is
   held, and "Seat on the stock" puts it under the part. Any other fixture that touches the stock counts as a holder. A
   setup with no workholding at all is not held, as before.
26. **A part hangs only in jaws.** That word needs a vise, a chuck or a mod vise that has the part. Over a plate or a
   block with no jaws in the setup, the word is "Held by something else": something that is not in the model holds the
   part. The post then writes with a warning each time. A word that was given before for such a plate asks again.
27. **A looser check: a known mesh error is the allowance of the #321 check** (#8432). The owner of this line said yes on
   2026-12-23. It stays out of a PR to main until the maintainer decides. A fixture with a known mesh error of at most
   0.1 mm is judged by its real faces, and the error widens the contact sideways. A larger or an unknown error keeps the box
   round the fixture. *Why:* a right imported vise round a cut stock was refused. A vise with its jaws in the stock, each
   side:

   | In the stock | Error 0.01 mm, before | Now | Error 0.1 mm, before | Now |
   |---|---|---|---|---|
   | 0 | refused | posts | refused | posts |
   | 0.015 mm | refused | posts | refused | posts |
   | 0.05 mm | refused | refused | refused | posts |
   | 0.15 mm | refused | refused | refused | refused |
   | 3 mm | refused | refused | refused | refused |

   The tool, its holder and its rapids are judged against the jaws as before.
28. **A looser check: a closed collet touches its work with its true bore** (#8432). The owner of this line said yes on
   2026-12-23. It stays out of a PR to main until the maintainer decides. The bore is drawn with 64 flats inside its circle, 0.024 mm on
   a bore of 40, so a collet closed on a cut bar was refused as steel in the stock. Only the question if the work stands
   in the collet reads the true bore. The tool, its holder and its rapids are judged against the drawn chuck as before.
29. **A convex body is judged by its own planes, and the kept answer goes with its document** (#8461). A wedge has four
   corners in plan and is no block: it was held where it stood clear. Up to 64 planes are cut exactly; other bodies go to
   the scan. A new and an opened document drop the kept findings, so the meshes of the closed one are let go.
30. **A small step in the jaws is a full grip** (#8461). 5-axis jaws press their teeth into straight sides over a few mm. A
   jaw that is itself low asks for half of its own height, not for 1 mm. A jaw with a dovetail lip has sloped flanks
   behind its edge: the seat check says that it does not judge them, and "I checked the seat" answers it. **Limit:** a
   dovetail cutter takes nothing off the stock that the next setup takes over, so the foot stays straight there. The hold
   of a parked vise names its ways out: seat it, delete it, or model what holds the part.
