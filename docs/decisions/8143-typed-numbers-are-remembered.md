## #8143 - An operation remembers which numbers were typed

**What was decided:** (owner, 23 Dec) a number that the user typed stays; one
that nobody typed follows the tool, the material and the machine; a speed and
its feed always come from one row of the tool.

The operation stores where each number that a tool gives comes from: feed,
plunge feed, stepover, stepdown, helix radius, lead and peck, each "typed" or
"tool" (`operation/origins.rs`, `Operation::origins`). It is not guessed from
the number: 1200 mm/min is both a typed feed and the start value of a kind.
- What an edit of the parameters changes is typed. So is each number that an
  MCP patch names, also with the value that it had.
- What a change of tool or material sets is the tool's. So is a suggestion
  that an operation without its own speed takes together with the tool's row.
- A new operation compares one time, when it is made: a number that its tool
  gives there is the tool's, each other one was stated.

**Files:** the project file has the word for each number (`origins`). No posted
number depends on it, so there is no version bump: an older build ignores it.
A project of before has no memory: each of its numbers counts as typed and
stays, and the command says so in one line: "Op1: F1200 kept, the file does not
say if it was typed (the tool: F2400)".

**One row:** the feed of an operation without a row for its material is that
of the tool's general values, the row that gives its speed. Before, it could
be the running feed, which follows the document's material. A Face takes its
feed and a plunge feed of a quarter of it from its tool too.

**Another tool:** a typed stepdown stays, unless it is deeper than the cutting
length of the new tool; a typed stepover stays, unless it is wider than the
tool. Then the tool's own number is taken, with a line.

**A suggestion saved in the tool** makes a row for the stated material, from
every page and from MCP. The general values, which speak for every other
material, stay. This replaces "else the `Unknown` row" of
`8143-stock-material.md` for a stated material.

**Another material under a typed speed or feed** (coordinator, 23 Dec):
- The speed is typed and the feed is not: the feed is the new row's feed per
  tooth (a drill: per revolution) at the typed speed, row F x typed S / row S;
  the plunge feed the same way. Before, the row's F came in at the old speed:
  F2400 of S12000 at S1500 is 8 times the chip.
- The feed is typed and the speed is not: the speed is the new row's, and the
  feed keeps its feed per tooth, so it goes down with a slower speed. It never
  goes above the typed number (#8151 has the whole rule).
- The status line, MCP (`kept`) and the page under Tool say it: "S1500 kept:
  0.050 mm/tooth of Aluminium 6061, F300". Where a typed number stays and the
  chip load is over the table, they say that too.

**Dropped:** comparing the number with the start values at each change (it
doubled a typed F1200), and an "Auto" state in each field (a change of every
page and of the parameters' file format).

**Limit:** a user who types on the page the same number that already stands
there makes no edit, so it is not remembered as typed.

**Main's pins refitted to this rule:**
- `tests/tool_cutting_rows.rs` `stating_the_material_seeds_tool_and_ops_in_one_undo_step`:
  a material without a row moves the untyped feed to the general values too,
  with the speed. It kept the brass row's F at the general S.
- `tests/hole_feed_rating.rs` `setting_a_new_tool_takes_its_feed_and_undo_restores_the_old_one`:
  the untyped feed still takes the new drill's; a typed one keeps its feed per
  revolution.
- `tests/hole_feed_rating.rs` `a_running_feed_lowered_below_the_material_row_is_the_rating`:
  the feed of the drill is typed there. One that nobody typed goes down with the
  tool, and the post has nothing to refuse.
- `tests/mcp_compact.rs` `get_job_summary_drops_the_machine_definition_and_default_fields`:
  a Face has its tool's feeds, no longer the fixed ones, so the summary shows
  them: at most 5 changed fields, and 2600 characters in place of 2500.
- `tests/stock_material_in_force/posted_pair.rs` (five): a typed feed kept its
  mm/min in another material, also at a sixth of the speed. It keeps its feed per
  tooth now, a drill at most what its row states. The check of the post still
  judges it at the speed that posts.
