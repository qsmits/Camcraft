## #7574 - Rotary Flow stepdown: the air read by station, with the whole tool, and under a lead or a lag

**Decided.** Rotary Flow's stepdown (#7470) gets two more ways to call a
move air. Each one only adds skips to the two tests of #7470, which stay
as they were. With no lead, no lag and a round blank the program is the
same, bit for bit.

- **The stock read by station (`rotary_ladder_field`).**
  - The kernel builds an envelope of the setup's stock mesh: an upper
    bound of the stock's radius about the axis over cells of azimuth
    (half a degree) and station (about as long as wide at the stock's
    radius; at most 2 million cells).
  - Each triangle is stamped over the cells of its own footprint with the
    radius of its farthest vertex. The footprint is the triangle's
    station range and its azimuth range (the arc its vertices span, or
    the whole turn when its shadow across the axis holds the axis),
    padded by one cell each way.
  - Why it is an upper bound: a point inside a closed stock lies on a ray
    out from the axis, and the ray leaves the stock through a triangle at
    the same azimuth and station, farther out. That triangle stamped the
    point's cell with at least the point's radius.
  - So the mesh must be closed: every edge shared by exactly two
    triangles, read on the vertices' exact bits. An open mesh builds no
    envelope. The stepdown then reads the enclosing cylinder, as #7470 did,
    and one note says so. A cutter whose lengths or radii are not finite
    numbers does the same.
  - A station past the stock's ends reads its end row: more stock than
    stands there, never less. Every grid index (rows and azimuth
    columns, in the stamp and in the test) is clamped to the grid
    BEFORE its one-cell padding, by one helper, so no far station can
    overflow it (review of #7955: a station at 1e20 overflowed the
    padding). A station that is not a number, or not finite, is never
    air.
- **Per triangle at its farthest vertex, not clipped to the cell.** A
  stock mesh is often a chord polygon of a round. The app's cylinder stock
  is one. The real bar stands at the vertices' radius across the whole
  facet, outside the flat facet itself. A triangle clipped to a cell would
  read the facet, inside the real bar: a move between the facet and the
  real bar would be called air with stock on it. Read by its vertices, per
  triangle, the mesh is read as #7470 read it whole, only locally.
  - So a round blank reads its own radius in every cell. A stepped bar,
    or a bar with a slot or flat roughed into it, reads each step as
    itself.
  - A flat face (a box's, a hex's) reads its far corner over its own
    azimuth span. The mesh cannot tell a flat from a chord of a round. A
    box or hex blank gains only along its length, or where its mesh is
    finer than its faces. Telling the kernel that the stock's flats are
    exact (the app knows a box stock) is a follow-up, not filed.
- **The swept tool, not the station point.** A move is air by the
  envelope when the whole tool clears it along the move.
  - The tool is read in pieces from the ball centre up: the ball, the
    flute (ball radius) to the flute length, the shank, the holder,
    stacked from the tip as the rest of the kernel stacks them. A flute
    shorter than the ball's radius starts the shank under the ball
    centre. Each piece is as long as the larger of the ball radius,
    1 mm and a 256th of the whole tool. The column stops at the
    holder's end (no spindle nose), as verify's column checks do.
  - A move between centres `a` and `b`, under the frame's cut poses `na`
    and `nb`, leans at most `lean = |lead| + |lag|` off each at either
    end. The controller moves the tip on the chord and blends the pose
    (slerp at the same parameter): the law the swept-ball guard already
    assumes. A machine that interpolates its axes linearly instead is
    not covered here, as it is not there.
    So a point at height `t` over the ball centre stands within
    `(r + t)(1 - cos(turn / 2)) + 2 |t| sin(lean / 2)` of the segment from
    `a + t na` to `b + t nb`. Here `turn` is the frames' turn plus twice
    the lean: the swept-ball guard's drift law, read at the height. The
    tool's own radius there is added.
  - A piece `[t0, t1]` therefore lies within `e` (read at its highest
    `t` and its farthest `|t|`) of the
    hull of its four points. Its lowest radius is the hull's distance
    from the axis less `e`. Its footprint is the hull's azimuths widened
    by `asin(e / d)` and its stations widened by `e`. It is clear when its
    lowest radius stands outside the highest cell of its footprint by
    1e-6 mm. The move is air when every piece is clear.
  - The ball piece is #7470's own bound (`chord - r - drift`).
- **Under a lead or a lag, the level above's moves
  (`rotary_ladder_trace`).** With no lead and no lag, #7470's retrace
  test stands: a move whose two centres both stand outside the level
  above's floor is that level's own move. With a lean, the pose depends
  on the travel, and a move's start pose is the pose the move before it
  left (or the pose the plunge took, at a span's start). The same two
  centres can sweep a different tool. So the ladder reads the moves
  themselves:
  - Each level is planned once with no such skip. Each cut chord is
    traced to the move the emitter wrote for it.
  - A chord is matched when its move is, bit for bit, a move a level above
    EMITTED: the same start tip, start pose, end tip and end pose. That is
    the very motion the controller ran there, so the very volume the tool
    swept then. The stock a level meets lies inside what every level above
    left, so a matched chord meets none of it.
  - Then the level is planned again with the matched chords skipped. The
    plan is deterministic, so the second plan holds the same chords.
  - In the second plan a cut chord after a skipped one opens a span and
    starts from the plunge's pose, so its motion can differ from the
    first plan's. That does not weaken the match: what a match relies on
    is that every motion a level EMITTED swept its own volume clear, and
    only emitted motions (the second plan's) enter the set later levels
    match against. A skipped chord's volume was swept by a motion above.
    At worst a sliver between the two start poses is left for a lower
    level, which reads the setup stock (a superset) and cuts it.
  - A chord whose window (its two held ball centres, bit for bit) occurs
    more than once is skipped only when every occurrence matched. A span
    that the path builder did not write one move per chord for (a dropped
    no-motion move) matches nothing.
  - What a skip changes in the moves around it is what every air skip of
    #7470 already changes. The next cut chord opens a span with the
    plunge's pose and is cut, and every cut move is proved as before.
  - Cost: a leaned ladder holds and splits each level up to twice. #7573's
    plan-once memo keys the flow pattern on what the plan reads. The
    station read, the trace and the matched set are not plan inputs:
    they act only on the held spans, after the pattern is planned, so
    they stay outside the memo's key and the second pass reuses the one
    pattern (pinned:
    `stepdown_station::the_station_read_and_the_leaned_match_stay_outside_the_pattern_memo`,
    one pattern planned, quiet, under a lead and under a lag, by either
    read).
  - An open stock mesh adds one note and no move: the #7573 shape pin
    (`stepdown_once`) counts the notes less that one.
- **Only Rotary Flow takes it.** The reads live in the shared ladder
  (`AirSpec`, `Rungs`), but Rotary Guided hands in neither. Its programs
  do not change.
- **The pins.**
  - `stepdown_station::with_no_lean_a_round_blank_plans_byte_for_byte_as_the_cylinder_read`:
    the station read on and off in the same run, on a closed round blank,
    with and without a lateral shift. The `Debug` text of the two programs
    is equal. On the suite's open blank, the moves are equal and only the
    note is added.
  - `stepdown_station::a_stepped_blank_and_a_prior_rough_skip_the_air_the_cylinder_kept`:
    a stepped bar, and a bar with a sector roughed down by an earlier
    operation. The station read skips more than the cylinder. Every move
    a level drops is read against the level planned whole: its whole tool
    (ball, flute, shank, holder, sampled along its motion) clears the
    stock by the sim's exact segment-to-triangle distance and a
    ray-parity inside test, or a level above cut it.
  - `stepdown_station::under_a_lead_and_a_lag_each_level_skips_the_level_above_move_for_move`:
    on a round blank under a lead and under a lag, the cylinder read
    skips nothing. The station read skips more than 100 moves on each
    level below the top. Each skipped move is, motion for motion, a move
    a level above emitted.
  - `stepdown_station::a_leaned_tool_over_the_step_or_the_slot_is_never_called_air`:
    a lead and a lag of 20 deg over the step and the slot. The station
    point would call air some moves whose leaned tool meets the stock
    (the test counts them, and needs at least one). The ladder drops none
    of them. Every dropped move that meets the stock is, motion for
    motion, a move a level above emitted (not only centre for centre).
  - Kernel: `rotary_ladder_field::tests` (no stock point stands above its
    cell, on a stepped, a slotted and a hex stock; a round blank's facets
    read the true round; a graze is never air; under a lag and under a lead
    the station point calls air where the leaned tool, read exactly, meets
    a step or a slot wall, and the swept read does not; a lead swings the
    shank into a flange the radial tool misses, which only the tilt term
    reaches; a short flute starts the shank under the ball centre) and
    `rotary_ladder_trace::tests`.
  - Changed by intent: `stepdown::a_lead_plans_every_level_as_the_finishing_pass_does`
    (levels below the top now skip the level above's moves),
    `stepdown_lean::a_leaned_level_holds_its_floor_and_takes_the_lean_in_the_air`
    (those levels now enter more spans, each leaned), and
    `stepdown::no_air_skip_drops_a_move_with_stock_on_it`. That test now
    finds the dropped moves by their ball centres, not their tips: a chord
    after a skipped one opens a span, so its start tip is the plunge's.
    Its oracle is unchanged.

**How this divides from #7511.** #7511 asks for the in-process stock of
the setup's earlier operations (the blank less what their toolpaths
removed) and of the operation's earlier levels. This change reads the
stock that the setup hands the operation, per station: a stepped, slotted
or other non-round blank, or the stock carried in from an earlier setup.
It also reads the earlier levels' own moves under a lead or a lag. It does
not simulate the earlier operations of the same setup. That stays #7511's
part. The envelope is where #7511 can carve.

**Dropped.**
- A triangle clipped to its cell (tighter on flats). It reads inside a
  round bar's real surface (above).
- Carving the envelope by the levels above, as verify's radial field
  does. A cell-based carve can never prove air for a move that only
  retraces the level above: the carve credits a cell by its worst corner,
  and the test charges it by its best. Identical moves have no slack
  between the two. The move-for-move match is exact, and it is cheap.
- Matching moves to within a tolerance. Bit-for-bit needs no argument
  about how close is close enough. A float that differs only fails to
  match, which skips less.
- Predicting each chord's pose inside the air test, so that each level is
  planned once. The pose law lives in the emitter (the lean, the pass's
  turn sign, the span's entry pose). Reading the moves the emitter
  actually wrote cannot drift from it.
- The swept read for the cylinder test too: the cylinder test reads the
  ball alone, and the tool above a ball that clears the cylinder goes
  outward. Changing it would change programs with no lean. Not touched.

**Cost to change later.** The envelope is one type with one query
(`swept_clear`). A carve by earlier operations (#7511) lowers its cells;
an exact-flats flag stamps clipped triangles. The trace is two small
functions over the emitted path.
