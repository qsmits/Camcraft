## #2886 - Fanuc fine boring: G76 Q only along the machine's stated shift direction

**Decided.** The Fanuc mill post (`fanuc.cps`) declares `fineBoring` and
writes a fine bore as `G99` / `G76 X Y Z R Q P F`, one whole block for each
hole, then `G80`. `Q` is the length of the operation's shift, positive.
The machine file states the direction that the control shifts its G76, as
`spindle.fine_bore_shift`: `"+X"`, `"-X"`, `"+Y"` or `"-Y"`, and states
`spindle.orientation: true`. The post writes G76 only when both are stated
and the operation's shift lies along that direction, with the same sign.
It refuses by name: an unstated or unknown direction; an unstated or false
oriented stop; a shift in the opposite sign, along the other axis, or
slanted; a shift that rounds to zero in the output unit; a chain with no
shift; a fine bore under G68 control rotation; and a G73 or G83 with no Q
of its own after a G76 in the same program. `P` is always written on G76
(`P0` for no dwell). Every other control keeps its by-name refusal, and
their output is unchanged.

**Sources.**
- FANUC Series 0i-MODEL F Operator's Manual for Machining Center System,
  B-64604EN-2/01, section 5.1, fine boring cycle (G76): format
  `G76 X_ Y_ Z_ R_ Q_ P_ F_ K_`; at the bottom the spindle stops at the
  fixed orientation position and the tool shifts by `Q` in the direction
  opposite to the tool tip, then rapids out and shifts back; `Q` is a
  positive shift amount (a sign is ignored); `Q` and `P` are kept as modal
  canned-cycle data, and `Q` is also the depth of cut of G73 and G83.
- FANUC Series 0i-MODEL F Parameter Manual, B-64610EN, parameter No. 5101
  bits #4 RD1 and #5 RD2: the shift direction of G76 (and G87) in the
  plane, `+X`, `-X`, `+Y` or `-Y`. The program cannot select it.
- Secondary, read to confirm the two above: a machinist's forum thread on
  an 18i control (a negative `Q` is ignored; the direction is set in
  5101.4 and 5101.5), and a published G76 article that gives the same bit
  table. The bit pattern itself is not used by the post: the machine file
  states the direction, not the bits.
- The direction in the plane's program axes is what the post compares.
  The engine mirrors an inverted or flipped axis before the post reads
  the stream, so the shift it compares is in the posted frame.

**Why.** The issue's plan for Fanuc: "The post can write `Q` only when
the machine file states that direction, and only when the shift of the
operation agrees with it. A different direction is refused by name." A
wrong direction pushes the stopped tip into the finished wall on the rapid
out (safety floor). Orientation: G76 has no meaning without the oriented
stop; the Centroid post already asks for `spindle.orientation: true`
(#6316), and the Fanuc post now asks the same, so a file that states only
the direction is not enough. `P0`: `P` is modal in the canned cycles, and
an earlier G82 or G89 dwell must not stay in force on the fine bore. The
modal `Q`: after a G76 the shift length is the modal `Q`, so a later G83
or G73 that states no `Q` would peck at it; the post refuses that peck
(today the drilling generator always gives a peck its depth, so this is a
guard, and no golden changes). G68: the post has no verified reading of
how the control's shift direction turns with a rotated coordinate system,
so it refuses instead of guessing; Bake into XY gives an unrotated
program, where the check runs on the baked shift.

**Dropped.**
- Mazak and Doosan G76 Q in the same PR: the issue groups them with Fanuc,
  but each post has its own cycle code; Doosan's tapping code is also in
  work on another issue. Left refusing by name, for a later slice.
- Heidenhain Cycle 202 (`Q214`, `Q336`): the 2026-11-21 test on the iTNC
  530 programming station verifies the syntax and the codes 0 to 4 for
  that NC version, but measures no shift direction, distance or spindle
  angle. The mapping from the operation's shift to `Q214`, and the spindle
  angle `Q336`, are not settled. Left refusing.
- Sinumerik `CYCLE86` and Mach4 `G76`: no word layout is settled in the
  repo. Left refusing.
- A Machines sheet row and the shipped machine files' `fine_bore_shift`:
  no maker's public data for the parameter setting of a shipped machine is
  at hand; the key stays unstated, and the Fanuc post refuses there.
- Writing `Q` for any shift and trusting the operator to match the
  parameter: a silent wrong direction is a gouge; refused.

**Cost to change.** Low. A new control family reads the same
`machine.fineBoreShift`; a G68 reading, once verified, removes one refusal.
