## #7522 - Horizontal A-swivel / B-rotary machine (G550 layout, Milling Machine Simulator 2)

**Decided.**

1. **`G43.4` for 3+2 and for continuous 5-axis.** `fanuc.cps` already writes
   `G43.4` and A/B words for each rotary that the machine states, with the
   angles from the shared tilt-chain solver. The game's control holds the tip
   under `G43.4` and also reads arcs and `G41`/`G42` at fixed A/B (#7522). One
   path serves both kinds of work.
   - Dropped: `G68.2` with `G53.1` for 3+2. The post has no Euler-angle path.
     A new one would need its own goldens and its own read-back, and the game
     reads the `G43.4` form for the same work.
2. **`G94` (mm/min), not `G93`.** Under tool centre point control the control
   holds F at the tip. `G93` is needed only where the post writes machine
   axes without TCP. The rotary feed cap of the post stays: it caps nothing
   here, because the machine file states no rotary rate.
3. **Post option `toolOffsetWords`** (`register` by default, `mounted`). The
   game's examples show `G43`, `G43.4` and `G41`/`G42` with no `H` or `D`
   word: the control uses the mounted tool. It is not known if the game
   refuses an `H` or a `D` word, so the post writes the form that the game
   shows. `mounted` refuses wear compensation by name: the control applies
   the full tool radius to a cutter-centre path. The default output of each
   other machine is byte-identical (all goldens of the post are unchanged).
   - Dropped: reading the choice from the machine file. No `.mch` key states
     a control's offset words, and a new key would change the machine grammar
     for one machine. The guide tells the user to set the option.
4. **Endless B unwinds to the nearest turn** (`cl::tilt_chain`, `unwound`).
   A B with no stated travel and an explicit `rollover: false` on a table
   chain where B rides on A takes the stream's angle plus the whole turns
   that bring it nearest to the held B. At A = +-90 the held B is kept (every
   B gives the same tool axis there). A cut that turns A or B more than 90
   deg past its tool-axis change is refused by name, as on the other nests.
   The rule is in the shared solver, so the post, the machine check and the
   replay read the same angles.
   - Why only with `rollover: false`: without it the solver keeps the old
     answer for every machine that states the pair. No shipped machine other
     than this one states an endless B with `rollover: false` on an A/B
     table chain, so no other output changes.
   - Not changed: each section starts with nothing held, and the post's
     upright return turns B back to 0 at the lifted Z between sections. A
     B at 360 then turns back by one turn at that point. The guide says so.
5. **+A turns the table face toward the spindle** (`sign_convention:
   table_rh` on A). The player gave the travel -45..+225 deg. With the ISO
   default (`tool_rh`) the top face (A word -90) is outside it, and the range
   up to +225 has no use. With `table_rh` the top face is A90. This is an
   inference: open question 2 of the issue. +B keeps the ISO default.
6. **EXAMPLE `nose_to_axis` 500 mm on A and B.** CamCraft's index-swing gate
   refuses every op on a machine whose work-turning rotary states none. The
   value is not known; it is marked EXAMPLE in the file's description and in
   the guide. The `G43.4` output does not read it.

7. **Strokes from the player's travels; no moving side claimed.** Each
   linear axis states `travel -L..L` and `stroke L` from the travels that the
   player stated (X 510, Y 825, Z 1350 mm), so the span check reads them. The
   `head` stands beside the axes: the player did not state which member
   moves in X, Y and Z, so the file is listed as open in the #4124 test.

**Not stated (unknown):** rapid and feed rates, spindle speed, tool count,
tool change position, safe retract Z, rotary centres. Absent is not zero:
nothing is judged or capped from them.

**Cost to change later.** A sign answer from the player changes one word in
the machine file and the goldens of the kit. Rotary centres add `pivot` /
`offset` only when the index gate can read them (today a non-zero pivot on
two turning rotaries is refused, #3127). A `G68.2` path would be a new post
option with its own tests.
