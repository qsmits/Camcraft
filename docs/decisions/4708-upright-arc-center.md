## #4708 - An upright frame translates every arc center

**What was decided.** `TiltedFrame::world_path` maps each arc of an upright
frame through one private helper, `upright_arc`. The helper moves the arc
center by the frame origin, in the word order of the arc plane. The three
upright arms use it: the XY arc arm, the vertical-plane arc arm and the
compensation-span arm. The XY arm and the vertical-plane arm became one arm.

**Why.** `ArcMove.center` is an absolute point. The XY arm copied the arc
and left the center in the local frame, so a plane origin that is not zero
posted wrong G2/G3 centers. The compensation-span arm read the center in
`(x, y)` order for each plane, which is wrong for an XZ center `(x, z)`.
No generator makes a compensated XZ arc today, so that second defect was
not reachable. One helper gives one rule, and a new arm cannot forget it.

**Considered and dropped.**
- Fix only the XY arm in place. Dropped: the issue asks for a check of each
  arm, and the compensation arm had its own word-order defect.
- Refuse an XZ or YZ arc in a compensation span. Dropped: the correct map is
  known and is the same as for the moves, so a refusal adds no safety.
- Add the pins to `frame.rs`. Dropped: the file is above the 400-line law
  already. The pins are in `crates/cl/tests/frame_arc_center.rs`.

**Cost to change later.** Low. The helper is private and has three callers
in one function. The pins are `upright_xy_arc_center_translates_with_the_frame_origin`
and `upright_compensation_arc_centers_translate_in_every_plane`.
