## #8143 - An operation remembers which numbers were typed

**What was decided:** (owner, 23 and 27 Dec) a number that the user typed stays. On the open
page one that nobody typed follows the tool, the material and the speed. A speed and its feed
always come from one row of the tool. The same holds outside of the page; a mark counts only
where its number is the one that its source gives (`8151-tool-change-keeps-vc-and-fz.md`).

The operation stores where each number that a tool gives comes from: feed, plunge feed,
stepover, stepdown, helix radius, lead, peck and the return feed of a Trochoidal slot, each "typed" or "tool"
(`operation/origins.rs`, `Operation::origins`). It is not guessed from the number: 1200
mm/min is both a typed feed and the start value of a kind.
- The typing is the mark. A number that the user types in a field, or that a patch names, is
  typed, also with the value that it had. A field knows the place that it writes, not a name,
  so each page is covered, and the operation graph and the feed per tooth too. A click in a
  field and out of it is not typing.
- An edit through a door that gives no names (a script with whole parameters) marks
  what it changes.
- What a change of tool or material sets is the tool's. So is a suggestion that the user
  takes.
- A new operation compares one time, when it is made: a number that its tool
  gives there is the tool's, each other one was stated. A number that a patch, a
  hole pattern, "Face to size" or a cut recipe names is typed.

**Files:** the project file has the word for each number (`origins`). A missing mark, one
under both words and one that nobody knows count as typed. No posted number depends on it, so
there is no version bump: an older build ignores it. For a project of before the command says
where a number of the tool is lower: "Op1: stepdown 5.000 mm kept, the file does not say if it
was typed (the tool: 1.000 mm)".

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

**Another material** (owner, 23 and 28 Dec): a speed and a feed that nobody typed are those of
the new material, up and down. A typed feed keeps its feed per tooth, so it goes down
with a slower speed. The status line, MCP (`kept`) and the page under Tool say it. Where a
typed number stays and the chip load is over the table, they say that too.

**Dropped:** comparing the number with the start values at each change (it
doubled a typed F1200), and an "Auto" state in each field (a change of every
page and of the parameters' file format).

**Main's pins refitted to this rule:** they are listed in the pull request.
