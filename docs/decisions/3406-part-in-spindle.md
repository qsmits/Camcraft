## #3406 - Part-in-spindle mode and table tool stations on a mill

**Decided.** A mill setup can state part-in-spindle mode: the mill
spindle holds the bar in a collet, and lathe tools stand on the table.
`SetupDef::part_in_spindle` holds the stock's length offset register
(`H`), the collet stick-out and outer diameter, and a list of table
stations. Each station gives one tool its own 1-based work offset, an
approach side (`-X` or `+X`) and a spindle direction (`M3` or `M4`).
`SetPartInSpindle` and `SetTableStation` are undoable commands. The MCP
tools are `set_part_in_spindle` and `set_table_station`, and `get_job`
shows the record.

- **The family door.** In an active mode, the setup admits the Turn
  family and a Drill with no cross holes. It refuses milling kinds and
  cross holes by name. The check is one early return at the top of
  `family_gate`, and the same check runs again at the post
  (`posting_family`).
- **The setup's work is judged as a lathe's.** Generation and the
  spindle law read `part_in_spindle::work_kind`, which is `Lathe` for an
  active mode. So the lathe's axial-hole door refuses an off-centre hole,
  and the spindle law refuses a bar whose axis is not world Z through the
  work offset. A mill reading would drill an off-centre hole into a part
  that turns.
- **The collet's rating.** `workholding_max_rpm` is required; an unset
  value blocks the post by name. The work-spindle limit of #1031/#1174
  applies to a part-in-spindle mill as to a lathe.
- **The post is refused by name.** No post section writes the stock's
  `G43 H`, a work offset for each tool, or the station's spindle word yet.
  A turning section through a milling post would come out as milling. So
  a part-in-spindle setup with work is refused at the program gate, by
  name. The post section is #4486.
- **Clearing and stating.** The setup must mount a mill to enable the
  mode. Enabling the mode also requires the setup to have no milling
  operations. Clear the mode only after all operations leave the setup.
- **Machine and tool changes.** Machine commands refuse a change that
  would leave a spindle-mode setup on a non-mill. This applies to a
  setup's own mount and to a document machine it follows. Tool deletion
  requires removal of each table station that names the tool. A tool
  rename (#4370) moves each table station that names the tool to the new
  name in the same undo step. These checks keep command edits valid for
  save and reopen. The loader still
  refuses malformed machine and tool references by name.
- **Conditional version barrier.** A file with spindle mode uses v86.
  Older readers refuse it. Without the barrier, an older reader could
  discard the mode and post an axial Drill with milling offsets and
  spindle direction. Files without the mode keep the unconditional
  version, v85. The step was v85 first. #4477 (sketch recipes) then made
  v85 unconditional, so the step moved to v86. This build reads a v86 file
  as v85 plus the mode. A compile-time assertion keeps the step above the
  unconditional version.

**Dropped.**
- Load-time repair of invalid spindle mode: removing a station or
  changing the mode on load could change the intended machining setup.
- An unconditional version step: ordinary files can still open in a v85
  reader.
- Stacking on #4288 (the laser PR also edits `family_gate`): the hook
  is four lines at the top of the function, far from the laser hunks,
  and #4288 is a conflicted draft feature. Whichever merges second
  refreshes.
- A tool-kind filter on table stations: a drill on the table is a legal
  station for an on-centre hole, so any tool is accepted.
- UI rows on the Setups page: the issue asks for commands and MCP tools.
  The UI is #4487.

**Cost to change.** The record uses one project key, one schema field,
and a conditional version barrier. The post section adds code in the
posting path and removes the program-gate refusal.
