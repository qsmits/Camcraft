## #8959 - A rapid over cut stock is read for the shank and the holder

**Decided:** The re-read of a lateral rapid against the stock that the program ahead left (`verify::acquit_traverses_by_prior`) reads the whole tool stack. Before, it read the cutter only.

- The column law named the rapid of the issue correctly. The re-read then removed the finding, because the trench is air for the cutter. This was the cause.
- Each shank or holder band that is wider than the cutter must clear the prior stock and the part, at its own radius and its own height over the tip. The bands are those of law (c), with the drawn neck and the holder body.
- A rapid that only a band holds gets the finding `ShankHit` ("shank/holder at move N collides with the uncut stock"). A feed at that place gets the same words. "Travels through stock" is wrong there: the tip is in air.
- The 3D Finish hop reads the same bound (`prior_band_ceiling`). With no explicit Retract, the planner lifts a hop over the walls beside its holder. With an explicit Retract the hop keeps that height, as before: verify refuses it if the holder meets a wall, and the user raises Retract.

**Why:** The laws for the shank and the holder read no rapid. The re-read against the solids at the clearance plane had the bands already. The re-read against the prior stock did not.

**Considered and dropped:**

- Sample points for rapids in law (c): that law reads the stock of its own operation, so the finding still needs this re-read. It also makes each verify slower.
- `RapidInStock` for a band: it names the wrong cause, and the note for the clearance plane would tell the user to raise Clearance.
- The bound of the part at the highest vertex of each facet, as for the cutter: a holder is wide, and a long slope that starts under it would read at its far top. The part is read at its highest point over the strip of the band.

**Not covered:** A rapid that stays in the cut of its own operation. The column law does not name it, so no re-read runs. This PR does not change that case and has no test for it.

**Stamp:** Three saved upright operations read Stale one time (`stamp_8959`): each 3D Finish, a Drill with Retract or Clearance under the judged top, and each other kind with Clearance under the judged top. The judged top is the highest of the part of the operation, the stock that the setup starts from, and a block that the setup declares beside a carried stock. The rapid law reads up to that height. Where the setup has no stock and takes none, the law reads up to the top of the part only, and so does the stamp. An operation with no known top (for example a refused carry) reads Stale too. All others keep their stamp: their rapids ride at or over that top.

**Cost to change later:** One list of bands in `Traverse`, one function and one scoped salt. No stored field, no project format and no parameter changes.
