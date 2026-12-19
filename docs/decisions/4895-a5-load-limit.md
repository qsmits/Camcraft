## #4895 - Step a5: the load limit refusal (stage 3)

**Decided.**

- Step a5 is row a5 of section 7.2 of `docs/design/path-kernel-k0-rev3.md`:
  "load (3): the load limit refusal (5); `STOCK_REACH_ELSEWHERE` no longer
  applies to the spiral", law `load_limit`. The stage function is
  `load::load_limit(region, stock, input, cuts)`. It takes the clearing
  region (for the tool and the load places), the stock reader, the step,
  the tolerance and the named corners (`LimitInput`), and the cuts as tool
  centre polylines at depth in cut order. It returns `Verdict<LimitReading>`
  or a `LimitRefusal` (the named refusal with its place, and for a read the
  reading and the step). No other stage changes, and no recipe calls it yet
  (a8 does). The kernel stays behind `CAMCRAFT_PLANNER`; no default changes.
- The material reading (5.2) is the radial width of new material across the
  feed direction: the length of material on the diameter of the tool normal
  to its motion, at the place. The design calls it "the radial width of new
  material in front of the tool (the depth of cut ae)", with the limit the
  step and, as a contact angle on a straight cut, `acos(1 - step / R)`.
  - On a straight cut beside a wall band the width is ae, and the contact
    angle is `acos(1 - ae / R)`: both readings agree.
  - On a curved cut they do not. The contact arc of a tool on a circle of
    radius rho with the radial step s spans
    `s (1 + (2 R - s) / (2 rho))` across the feed: 1.71 for the step per
    turn of control 1 (17.8 / 12 = 1.483) at rho 21, and 2.4 at rho 5, both
    above `1.6 x 1.05`. A contact-angle reading would refuse the spiral of
    control 1, which section 6 and the maintainer's measurement (the
    reference spiral grows at the cap rate, 1.6 a turn) say is within the
    limit. The width on the diameter is s on the same circle. The limit of
    5.1 is "the radial step per turn and the new material per stroke never
    exceed the step", so the width is the reading.
- The stock that a read sees: the stock reader, less the discs of the
  places of the cuts that lie at least one tool diameter of path behind the
  place (a jump between two cuts counts as path). The path within one tool
  diameter is the same stroke: its discs clear the diameter of the place
  itself (a place one read spacing back clears all of it but its ends), so
  they cannot count as earlier cuts. A disc farther back is an earlier cut
  (the turn before, the pass beside). On a straight path a disc one tool
  radius back already misses the diameter; one diameter also holds on a
  curve of radius 2 mm and more (the spiral starts on the flat circle, r0 3
  in the controls). Where the path turns back within one diameter (a
  turn-back, a sharp corner of the path) the read counts material that the
  same stroke has cleared: it reads high, never low.
- The read is exact where it can be and reads high where it samples:
  - The places are one eighth of the tool radius of path apart
    (`SAMPLES_PER_R` of `law.rs`, the spacing of the existing reads), and
    the last point of each cut. Each
    place is a tool disc, and each disc gives one exact interval of the
    diameter. The discs at the places clear less than the swept band
    (scallop at most `gap^2 / (8 R)`, 0.0078 mm for R 4): the read is high.
  - The rest of the diameter is read from the stock reader in pieces of at
    most `delta = step x PLAN_TOL / 4` (0.02 mm for step 1.6). A piece
    counts as material when either end is, and an unknown point is
    material: a band reads high, by at most `2 delta`. A piece of material
    thinner than `delta` that lies between two samples can be missed, as
    the raster misses slivers (#4615, #4636); the construction reading of
    the guide covers that weakness (`4895-load-limit-check.md`).
  - `LimitReading::resolution` reports `gap^2 / (8 R) + 2 delta` (0.048 mm
    for the controls, under the tolerance `step x PLAN_TOL` = 0.08).
- This is not the raster of `law.rs` that 5.2 names. That raster has cells
  of R / 20 (0.2 mm for R 4) and reads the contact angle in whole degrees:
  its error on a width is about one cell, above the tolerance of the limit
  (0.08 mm), and a raster fine enough (0.028 mm) needs about 15 million
  cells for control 2, above its own work bound (4 million). The reading
  here keeps the purpose of the material reading of
  `4895-load-limit-check.md` (it does not trust the guide; it reads links,
  turn-backs and entries that the cuts carry) and is exact on the cleared
  part. The stock reader is the same trait.
- Refusals, each a named `const`: `LOAD_OVER` (a reading above
  `step x (1 + PLAN_TOL)` outside a load place, at the first such place,
  with the reading and the step); `FULL_WIDTH_SLOT` (a read whose whole
  diameter is material: 180 deg); `BAD_LIMIT_INPUT` (stage Recipe: a step or
  tolerance that is not a positive finite number, a step above the tool
  diameter, or a tolerance above the tool radius, the recipe row of 5.4); `BAD_LIMIT_CUT` (a cut point that is not
  finite or above 1e12 in size); `LOAD_PLACE_NOT_A_CORNER`; `LIMIT_TOO_LONG`
  (above 4 000 000 reads, the bound of the spiral points, counted before
  any read). A region that is not planar is the existing `LOAD_NOT_PLANAR`.
- The load places (Q16): the disc of one tool radius (plus the tolerance)
  about a sharp convex vertex of the clearing region. The caller gives the
  corner places of the boundary field (`LimitInput::with_corners` takes
  a3's `CornerPlace` values, not points), the same vertices that the
  convex corner places use (`4895-convex-corner-place.md`: "the two terms
  sit at the same vertices"). A sharp convex vertex is thus the one of a3
  (`4895-a3-boundary-field.md`: a corner sliver of the corner round, with
  no angle threshold). The stage checks each place against this region:
  its vertex must lie within the tolerance of a vertex of the clearing
  region where the region turns convex, and both tangent points of its
  round (on its two walls) must lie within the tolerance of the boundary
  of the clearing region, else `LOAD_PLACE_NOT_A_CORNER`. So a place of
  the field of another region is refused, also at a vertex of this region
  that is near straight (a turn of float noise, or one chord of a
  flattened arc). A reading above the limit in a load place is a note with
  its place (the worst read of each place).
- The tolerance is at most the tool radius (`BAD_LIMIT_INPUT`, stage
  Recipe, before any read; the text names the tolerance and the tool
  radius). It grows the load place, and an unbounded tolerance made every
  place exempt and let any vertex near a named point pass, so a caller
  input switched `LOAD_OVER` off (review of #7495). The design and the
  decisions name the place as the disc of one tool radius and no bound of
  the tolerance; the tool radius is the bound that the review named, and
  no other number is made up.
- `FULL_WIDTH_SLOT` has no exemption in a5, in a load place either: 5.2
  names "a named slot" as the only exemption, Q16 exempts the reading of
  the load limit, and milestone a has no named slot (the spiral opens on the
  helix and the flat circle). The stricter reading is taken; the slot kinds
  of milestone c name their slot.
- The finish lap (exempt by 5.1) is not read in stage 3: it is made later
  (stage 7). The law suite on the plan after the fit stage (a7, a8) reads it
  as exempt.
- `STOCK_REACH_ELSEWHERE` stays the refusal of constant engagement on the
  stock (`Reach::Stock`). The spiral does not take that load choice: its
  load is `load_limit` (check only, 2.2 "load (check only)"). `LoadControl`
  does not change; the a8 recipe calls the check.

**Why.**

- Decision 8 of #4895 and 5.1: the planner refuses a plan that breaks the
  limit; Q16 names the only exempt places.
- Prime Directive: a load that the stage cannot show within the limit is
  refused by name, never passed. The sampled parts of the read err high,
  but for a sliver thinner than one stock piece (above).

**Dropped.**

- The contact-angle reading of `law.rs` against `acos(1 - step / R)`: it
  refuses the spiral of control 1 (above).
- The raster of `law.rs` for the width: its cell is above the tolerance.
- The crescent of new material at the front edge as the reading: across
  the feed it spans the contact arc, the same over-read on a curve.
- An exemption of `FULL_WIDTH_SLOT` in a load place: no rule gives it.
- Bare points as the named corners with the test `turn > 0` (the first
  head of #7495): any left turn passed, float noise on a straight edge
  and one chord of a flattened arc included (review of #7495).
- Making the a3 corner test (`corner_walls`) public for this stage: a
  change of a3 code; the `CornerPlace` values carry its result.
- A named minimum turn angle: no design or decision names one, and a3
  drops the angle reading on purpose (the flattened circles of controls 1
  and 4 have many vertices below 180 deg); no number is made up.
- A smaller named bound of the tolerance (a fraction of the tool radius):
  no design or decision names one.
- A new `LoadControl::Limit` variant in the load trait: the trait takes an
  ordered set and no corners; the spiral is not an ordered set before a8.

**Not covered.** A cut that meets material only ahead of the tool centre
and turns back before its diameter reaches it (a head-on nibble shorter
than one tool radius) reads no width there. No strategy of milestone a
makes such a move: the spiral and its lap cut sideways. The hairpin stage
(b3) checks its own moves (`HAIRPIN_AHEAD`); links are read by `links.rs`.

**Cost to change later.** Medium. One module pair (`load/limit.rs`,
`load/width.rs`) and its law (`tests/laws/load_limit.rs`); no caller yet.
A change of the reading moves the readings of each kind at step 3 or later.
