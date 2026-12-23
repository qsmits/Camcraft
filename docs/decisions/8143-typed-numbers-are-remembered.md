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
- Each creation says which numbers it was asked for (`CreateOperation::stating`):
  `add_operation`, a hole pattern, a quick op and face to size name them, a
  recipe states all. They are typed, also where they equal a start value or the
  tool's number. For the rest a new operation compares one time: a number that
  its tool or its kind starts with is the tool's, each other one was stated.
- "Save in the tool" and "Apply suggestion" show a speed and a cut feed, so only
  these become the tool's (a drill's feed is the one that its cycle posts). A
  typed plunge feed is a limit and stays typed.

**One law, one gate** (second read, 23 Dec: seven doors each had a
calculation of their own, and each was wrong in its own way).
`cutting_law::automatic` gives every automatic number fresh from one row of the
tool, for the material of the operation's setup, at the speed that holds: the
row's own, or the typed speed with the row's feed per tooth. It does not look
at what stands in the field, and it does not compare an old proposal with a new
one. `cutting_law::settle` puts them in the numbers that nobody typed.

`History::execute` is the gate: it looks at the tool, the material and the
speed of each operation before and after a command. Where one of them changed,
the operation is settled, in the same undo step. So a command cannot forget the
law. The doors, and what each does besides the gate:

| Door | Its own part |
|---|---|
| Material of the stock or the document | the words on what was kept |
| Tool of an operation (page, library, MCP `set_tool`), "A copy for one" | typed Vc and typed feed per tooth stay (`tool_change`) |
| Apply on the page | the page shows the numbers before (`put_tool_in_draft`, `settle_draft_speed`) |
| A typed speed, or none again (page, MCP) | - |
| Paste, duplicate | settled for the setup it lands in; a copy from an old file learns its origins at the copy |
| Move to another setup | - |
| Apply suggestion, Save in the tool | the row; every automatic user of that row follows |
| An edit of the tool itself (row, speed, size) | typed numbers stay as they are |
| Another machine on the setup | the limits of a suggestion |
| A new operation | its maker seeds it from the tool; the suggestion is put in where it is the source |
| Delete of a stock or a setup, and each command not named here | - |
| Undo, redo | the exact state; nothing is calculated |
| Open a file | nothing moves |

**The source of the automatic numbers** (owner, 23 Dec), in this order:
1. The tool's row for the material of the operation's setup.
2. A shipped tool that has no such row and states its own material: the
   suggestion, speed and feed and plunge feed together, inside the limits of
   the machine. It goes into the operation, never into the tool. The page says
   "from the suggestion for Mild steel: the tool has no values for it".
3. The tool's general values, with the warning as before: the user's own
   tools, a tool that states no material, a stock without a stated material.

The speed of source 2 is the operation's own speed (`spindle_rpm`), and the
origins say that nobody typed it. So S and F have one source at the post too,
and an older build posts the same numbers. "Back to automatic" gives it again.

A shipped tool is one whose cutter, general values and shipped rows are as in
the catalog. A changed one is the user's own. The tool's own material or flutes
where the catalog states none, and a row that is added for a material, do not
make it his own: a suggestion saved for steel must not move the brass
operations of the tool to its general values.

A suggestion that is raised for a thin chip (an adaptive load) states the ramp
feed and the lead-in feed without the raise, as "Use suggestion" does. These
two have an origin too, so they go with the next material.

A turning suggestion is not a source: its Vc is the tool's G96 word, so it
cannot go into the operation alone.

Nothing moves when a project opens. Generate and Regenerate change no number.
An operation of an old project gets the new source at its next door: another
material, tool, setup, machine limit or speed, or a paste.

**A typed speed moves the automatic feed at once:** S1500 typed on a row of
S12000 F2400 is F300. The pair would be split otherwise. The path is out of
date then, as after each change of a feed. The page says it under Tool before
Apply: "the feed goes with the speed: F300 at S1500, 0.050 mm/tooth".

**Files:** the project file has the names under the word (`origins`). No posted
number depends on it, so there is no version bump: an older build ignores it.
A project of before has no memory. There a number that is exactly what the
earlier tool and material gave follows; each other one stays. A number that
equals the kind's start value stays too, and the command says so in one line:
"Op1: F1200 kept, the file does not say if it was typed (the tool: F2400)".

**A file of before** is read in one way, at an edit and at a copy: a number that
is exactly the row's own, per minute, is the tool's, also under a typed speed
(builds of before did not scale it). A number that only a scaled row would give
is no proof, so it stays.

**The words of the source** come from one place (`cutting_law::Sources`), from
what the law wrote and not from the tool: "the suggestion for mild steel", "Mild
steel (this tool)", "the tool's general values (Aluminium)", "typed", or one for
the speed and one for the feed where they differ. The page's "Values from", the
folded Cutting data group, the speed line, the chip-load lines (Issues and Post)
and MCP (`values_from`, where a material is stated) use it.

**The count before "Save in the tool"** is what the save moves, counted with the
law itself, under the pointer only.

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
- The feed is typed and the speed is not: the feed stays, the speed is the new
  row's.
- The status line, MCP (`kept`) and the page under Tool say it: "S1500 kept:
  0.050 mm/tooth of Aluminium 6061, F300". Where a typed number stays and the
  chip load is over the table, they say that too.

**Dropped:** comparing the number with the start values at each change (it
doubled a typed F1200), and an "Auto" state in each field (a change of every
page and of the parameters' file format).

**Limit:** a user who types on the page the same number that already stands
there makes no edit, so it is not remembered as typed.

**A speed that nothing checked** (last review, S3): an operation with a path,
in a stated material, on a tool that the table speaks for but that does not
state its material (or a mill its flutes) has a Review row in Issues, with a
button to the field: "the speed of DR-1000 was not checked for Mild steel: the
tool states no material". The post goes on. No material is assumed for a
shipped tool. A tool with its own values for that material gets no row. Kinds
that no table speaks for (reamer, tap, thread mill, turning) get none either:
there is no field that would make the check run.

**Main's pins refitted to this rule:**
- `tests/tool_cutting_rows.rs` `stating_the_material_seeds_tool_and_ops_in_one_undo_step`:
  a material without a row moves the untyped feed to the general values too,
  with the speed. It kept the brass row's F at the general S.
- `tests/hole_feed_rating.rs` `setting_a_new_tool_takes_its_feed_and_undo_restores_the_old_one`:
  the untyped feed still takes the new drill's; a typed one keeps its feed per
  revolution.
- `tests/mcp_compact.rs` `get_job_summary_drops_the_machine_definition_and_default_fields`:
  a Face has its tool's feeds, no longer the fixed ones, so the summary shows
  them, each asserted with its value, and 2600 characters in place of 2500.
- `tests/stock_material_in_force/posted_pair.rs` (two): the edit types only the
  plunge feed that it means; the Face's plunge feed follows its feed.
- `tests/stock_material_reseed.rs` `a_saved_face_keeps_its_depth_on_open_and_on_a_tool_change`:
  the file of before has no origins; 22 mm on a face mill of 6 mm gives way.
- Pins that used a shipped tool as an example of general values under a stated
  material now use a tool of the user's own and state their feeds:
  `tests/cutting_data.rs`, `tests/stock_material_in_force.rs`,
  `tests/stock_material_in_force/posted_pair.rs`, `ui .../chip_load_rows.rs`,
  `ui .../own_suggestion.rs`. `tests/cutting_unknown_row.rs` counts the shipped
  tool that takes the suggestion for copper.
- `tests/mcp_deburr_incomplete.rs` states its feeds: a new speed moves an
  automatic feed, so the path would read out of date.
- `tests/chip_matrix.rs` judges a shipped tool before "Apply suggestion" too.
- The recorded chat turns (`q08-*.json`) expect the suggestion for aluminium.
