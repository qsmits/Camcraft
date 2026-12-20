## #6137 - a stated maximum chip load, from tool data (slice 1)

**What was decided.**

1. The limit lives on the tool: a new optional field
   `Tool::max_chip_load` (mm per tooth). `None` is "not stated" and checks
   nothing, the same unstated-limit law as the machine limits
   (`cutting_limits.rs`). It is not a per-row value; a row can override it
   in a later slice if a shop asks for that.
2. One mapping: `Limits::with_tool_chip_load` adds the tool's stated limit
   to the judged machine limits. The Recipes tab's held edits read it
   through `recipes_held::limits_of(world, tool)`, so a feed edit whose
   chip load is over the limit is refused by name and put back, never
   clamped (`recipes_held::apply`, the existing `within` check).
   One rule covers the class (review of PR #7716): every Recipes-tab edit
   that changes the rpm, the feed, the chip load or the flute count goes
   through `apply` with the limits. That is the Vc field and the rpm
   fields (held value kept), the flute count (every row), and the three
   routes that enter a feed: the row's Chip load field, the table's Feed
   column and the base row's Feed (`held_edit` and `held_base` judge an
   entered feed first, as it stands). The machine's stated `max_feed` and
   `max_rpm` are judged the same way on those routes. A row that is already
   over a limit refuses a step that is still over it; a value under the
   limit is taken (typed or dragged).
3. Validate early: `Tool::why_not_sane` refuses a stated limit that is NaN,
   infinite, zero or negative ("maximum chip load ... must be a finite
   number over 0"). Every tool command (AddTool, ChangeTool, MCP add/edit),
   the tool library and the project load run that check, so an unusable
   limit is refused when the tool is saved, not in the generator.
   Should one still reach the mapping, it reads as 0 and refuses every
   chip load over zero: it fails closed.
4. Project file: an additive key `max_chip_load`, written only when stated,
   with `#[serde(default)]`. A file with a stated limit steps to a new
   conditional version, v103 (`MAX_CHIP_LOAD_PROJECT_VERSION`), above
   #7127's v102, by the pattern of `manual_load_version.rs`. A file without
   the key keeps its version and saves again byte for byte.
5. The UI: one row "Max chip load" on the Recipes tab, under the base
   row, for rotating tools only. It is the existing numeric field of the
   chip load inputs (`recipes_speeds::field`, the kit's numeric seam), in
   mm or inch by the document unit, converted with
   `units::from_display_unsnapped` (#7230, merged): a chip load is finer
   than the micron lattice. 0 in the field states none. The row edits the
   draft only; the editor's one Apply lands it as `ChangeTool`, one undo
   step, so undo restores the old limit.
6. MCP: the key rides the tool definition (`add_tool`, `edit_tool`; the
   descriptions name it). `null` in an `edit_tool` patch clears it.
7. Tool library (`.camtools`): the key rides the same tool definition. A
   library with a stated limit steps to version 11
   (`MAX_CHIP_LOAD_VERSION`), written only when a tool states one - the
   pattern of every library step since `LEFT_HAND_VERSION` - so an older
   build refuses the file by its version. A library without one keeps its
   older number, and an older file loads unchanged.

**Why.** The machine file states no chip load; the tool maker states it
per tool. A field on the tool keeps one reading for the UI and MCP (the
reason PR #7001 moved the mapping to the app). A conditional version step
keeps an older build from opening a file and dropping the limit without a
word, as v102 does for the manual-load mark.

**Considered and dropped.**
- A limit from the material table windows: those are starting values, not
  limits (release comment of 2026-12-16, "Do NOT").
- Clamping an edit to the limit: the Prime Directive refuses by name.
- No version step (a plain additive key): an older reader would accept the
  file and lose the limit on its next save.
- A text field (the helix angle pattern): a chip load needs the unit lens
  of an inch document; the numeric field of the chip load inputs has it.

**Not in this slice.** The cutting suggestion (`cutting::compute`, MCP
`suggest_cutting_data`) does not yet hold its suggested chip load under the
tool's limit; the UI and MCP suggestions stay one number set (the parity
test is unchanged). The Suggest button writes a row's rpm and feed
without the held edit, so a suggestion over the limit stands until the
user edits that row (any rpm, feed, chip load or flute edit of it is then
judged). This is the next step to take with slice 2 (the chip-thinning
basis), which changes that function. The operation page's Feeds fields
(fz and plunge fz) set an operation's feed, not a Recipes row; they are
outside this slice too.

**Cost to change later.** Moving the limit to a cutting row adds a row key
and a second lookup in `with_tool_chip_load`; the tool field can stay as
the default. Folding v103 into the ladder needs the same remap as v102 when
`PROJECT_VERSION` moves (a build-time assert stops the build until then).
