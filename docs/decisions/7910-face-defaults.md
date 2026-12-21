## #7910 - a new Face faces the whole stock top with rows that fit (flow slice 12c)

Owner decisions F1-F8 of the Face proposal (21 Dec, "Yes to all"), its
section 6 refinement of F7, and O13 of the operations proposal. Refs #6367.

**What was decided**

- **Seed from the tool (F3, F5).** A new Face steps over 75 % of the real
  cutter diameter (`seed::FACE_STEPOVER`), and its stepdown is the tool's
  cutting length (`flute_len`, the inserts' length on a face mill). The
  part seed (`seed_for_part`) then sets From = stock top, To = model top and
  turns the equal-steps ladder on: one pass when the cutting length covers
  the skin, else the fewest equal steps no deeper than it. The first level is
  always below the stock top, never in the air. A tool with no cutting length
  keeps the old 5 mm as the most per pass. A tool's stated cutting-data row
  (stepover, stepdown) is seeded after this and still wins: it is the
  maker's or the user's own number.
- **Whole stock top, no pick (F1).** Already true since slice 12: a new Face
  has the stock as its source; a pick only narrows the area.
- **Row direction (F4).** A new `FaceRows` choice (Along X / Along Y / Auto)
  lives in Face's `picks` value (`LadderPicks::face_rows`), the place #2832
  chose for the equal-steps mode, so none of the ~320 Face literals in the
  tree changed. Auto runs the rows along the side that needs fewer rows, and
  on a tie along the longer side; a cutter wider than the area makes one
  centre row. It is applied as a quarter turn of the frame the facer lays its
  rows in (`boundary_turn`), so climb and the blends keep their sense. An
  area control that lays the rows along an open chain keeps its own turn.
  The file key `rows` is absent for Along X, so every saved project loads
  with its old rows and saves byte-identical; new Faces write `auto`. No
  project version step (as for `holes` and `equal_steps`): an older build
  reading `auto` runs X rows, a different but not a wrong path.
- **Holes (F6).** The new default for a new Face is the existing "cut across
  air" law (`FaceHoles::CutAir`): a hole is cut straight across at feed,
  whether the stock is still solid there or it is already open, and the rows
  lift only over part material standing above the cut plane. That is the
  "Auto" rule of the proposal, so no new variant was added; the page can
  name it "Auto" (slice 13). "Lift over" stays a choice; saved files keep
  their stored law (absent = Lift).
- **Start and exit (F7 refined, O13).** An exit the row count cannot reach
  from the start corner is met by one more row, the rows spaced evenly over
  the same band: the stepover only goes down (n rows at the set value become
  n + 1 at span / n), and the path says `stepover 37.500 -> 35.800 mm: the
  last row ends at the exit`. An exit that fits keeps the set stepover and
  the old snapped ladder, to the byte. The parity refusal is gone; the one
  case left is a single centre row (the band is no wider than the tool), which
  cannot grow: it is refused by name and the words say what works (put the
  exit at the row's other end, start at the exit's end, or clear it).
- **All-air Face (C5).** A current Face whose path carries the "cuts no
  material" note reads `needs_review` in MCP `generate` rows and in
  `get_job`, never `ok` (`operation::air_reviewed`). The note still holds no
  post, as before; only the word changes.
- **Stale caches.** Every saved Face without both a start and an exit pick
  generates exactly as before, so `GENERATOR_OUTPUT_VERSION` stays 8 (a
  bump would stale every cache of every kind and re-record unrelated digest
  pins). The one saved Face whose path changes is one with both picks (an
  unreachable exit was refused, now it is cut): its digest gets its own byte,
  so such a cache reads Stale once and never posts as current.

- **Even rows and a rapid entry (walk 2, 22 Dec).** The first-five-minutes
  walk saw a new Face's rows at Y -19.30, -0.25, +9.02 (a thin last row) and
  a 27 mm plunge through air at the plunge feed. A Face seeded on its part
  (`seed_for_part`: ribbon New, MCP `add_operation` without stated depths)
  carries `picks.fitted` (file key `fitted`, absent on every earlier file;
  a script or request that states its depths keeps the plain law, so the
  committed example programs stay byte-identical): its rows
  are spaced evenly at the ladder's own row count (the stepover only goes
  down: 14.16 / 14.16 under the set 19.05), and its entry rapids down to
  2 mm over the stock that stands (`seed::FACE_FEED_GAP`, over the Top when
  that is higher) and feeds only from there. A feed height at or under the
  cut, or at or over the clearance plane, or no known stock top: the old
  plunge from clearance. Saved Faces keep their path and digest; a fitted
  Face writes its own digest byte. Dropped: a feed height field on the page
  (no Face field holds one; the 47 `FaceParams` literals stay), gating on
  `rows = auto` (switching the rows would have dropped the even spacing).

**Considered and dropped**

- A new `rows` field on `OpParams::Face`: about 320 struct literals across
  app and ui tests would change; the `LadderPicks` slot is the precedent.
- A new `FaceHoles::Auto` variant: the behaviour is `CutAir`'s; a variant
  would break the UI's exhaustive match for a name only.
- Holding the post for an all-air Face: it would turn the operation page's
  "Review" into "Post refused"; the proposal asks for the word, not a hold.
- The proposal's refusal words for a cut below the part top, a boss above
  the cut plane and a non-flat tool: the generator does not detect these
  cases today (the verify laws flag a gouge as a warning), so no words were
  added without a detection to test. Left for a later slice.

**Cost to change later**

The row choice and the hole default are plain params; the page (slice 13)
shows them. Moving `face_rows` out of `LadderPicks` later is one field and
its two DTO lines.
