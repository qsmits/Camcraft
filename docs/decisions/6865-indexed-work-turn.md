## #6865 - Playback of an indexed (3+2) op turns the work on a work-turning rotary

**What was decided.** The playback's work turn (`Seg::work`, #4266) is
given to an op with a `tilt` on a machine whose rotary turns the part.
The line is the machine's stated work-turning line through the WCS
origin (`rotary_stated::axis_lines_of`, the same reading the index-swing
clause and the rotary kinds use). From those lines the playback takes the
first one that stands the op's tilted tool axis upright. If no line does
that, the op keeps today's draw. An upright tilt (A0 B0) turns by zero,
so it draws as today. The choice is
made in the display code only (`work_turn_of` / `indexed_line` in
`crates/ui/src/egui_app/shell/simulation.rs`). `fixture::rotary_axis_of`
does not change.

**Why.** The issue asks for the display to change and for no verdict to
change. `rotary_axis_of` feeds the collision laws (`fixture_struck`,
`job`, `first_traverse_live`, `stock_sim_rotary`), so changing it could
change a verdict. The existing work-turn mechanism (`play_turn`,
`turned_tool`, `work_turn::play_view`) already turns the part, the
stock, the turning fixtures and the path lines. It also stands the tool
upright for each pose that lies square to the line. A tilt is one fixed
pose, so the same mechanism covers it with no second code path.

**Considered and dropped.**
- Extend `rotary_axis_of` to tilted kinds: one line, but it changes the
  inputs of the verify laws, and the issue rules that out.
- Always take the first stated line: on a machine with two work-turning
  rotaries (a trunnion), a compound tilt needs both. One line would then
  read as "POSE NOT REACHABLE", which is false. Taking only a line that
  stands the pose upright keeps today's draw in that case. The trunnion
  compound index is not drawn turned. That needs a two-line work turn,
  which is outside this issue.
- Read the line from the path's poses instead of the tilt: the tilt is
  the op's statement and is the same for every move. The path's axis is
  derived from it.

**Cost to change later.** Low. One display function. A two-rotary work
turn would replace `indexed_line` and `WorkTurn` together.
