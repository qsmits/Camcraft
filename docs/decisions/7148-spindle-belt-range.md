## #7148 - A job kept in one spindle belt range (Tormach)

**What was decided.**
- The choice is a post option of the Tormach PathPilot post, `spindleRange`, with the values `any` (the default), `low` and `high`. `low` is the machine's lowest range (`.mch` spindle.ranges) and `high` is its highest. It is set by the existing post-options command and MCP tool (`set_post_options`), per document or per setup. No new schema field and no new command.
- The post writes no `message()` for a speed outside the chosen range, because a host message blocks the post. It writes a comment before the spindle starts, `(SPINDLE 400 RPM IS BELOW THE HIGH BELT RANGE MINIMUM OF 525 RPM)`, and then the belt note names the range that the speed needs. When the chosen range serves a speed, the note names it, `(SPINDLE 2500 RPM IN THE HIGH BELT RANGE)`, also where both ranges serve that speed.
- Verify reports one non-blocking finding for each operation outside the chosen range (`kind: spindle_belt_range`, `blocks_post: false`), from `GateReport.warnings` (`crates/app/src/posting_belt_range.rs`).
- A speed above the chosen range is warned the same way as a speed below it.
- On a machine with fewer than two ranges, the choice is ignored, and the program states that in a comment. A value outside the choices (a hand-edited project) is refused by name. The command layer refuses it first.
- `any` posts byte for byte as before, so no golden changed. Issue item 3 ("name the low range too") was already true on main: 400 rpm on the 770MX posted `(SPINDLE 400 RPM NEEDS THE LOW BELT RANGE)` before this change. It is now pinned.

**Why.** Post options are already stored in the project, undone, validated against the script's declared choices and reachable from MCP. A machine-file or setup field would need a new command, an MCP surface and a schema change for a choice that only a belt-drive post reads.

**Considered and dropped.**
- A setup field for the allowed range: too much new surface for one post.
- Naming a middle range of a machine with three or more ranges: no shipped machine has one. The enum lists low and high only.
- Clamping the tool rpm to the range minimum in `apply_cutting_data` / `add_tool` (optional in the issue): it would silently change a cutting speed. It is not done.

**Cost to change later.** Another belt post can declare the same `spindleRange` option, and verify then judges it with no change. If a machine with a middle range comes, it needs a new enum value in the script and in `posting_belt_range::chosen`.
