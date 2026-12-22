## #3291 - The number of a tool belongs to the tool on a machine (flow slice 49b, D17)

**Decided.** Each control has its own tool table, so a tool can have another
number on one machine. `SetToolNumberOn` states it for the machine of a setup
(its mount path); the tool keeps its own number on every other machine. The
post, the tool list, the read-back, the reservations and the clash law read the
number of the machine that the setup mounts. A new tool takes no number that
any tool has anywhere.

**A document that states none** is saved and posted byte for byte as before: no
key, no version step.

**Two tools never post one number on one machine.** The two commands refuse it
by name. A clash that a later change makes (another machine, a moved
operation) holds the post by name, as before.

**File.** The key `numbers_on` on a tool steps the project version to 109. An
older build ignores an unknown key and would post the tool's own number, which
can load another tool, so it must refuse the file.

**Readers without a machine.** The NC simulation does not know the machine of a
program. A number that is two tools on two machines is not mapped, and the
reason names both; the tool map of the caller decides. The controller tool
tables are written for the machine of the active setup.

**Screen.** The tool editor has one row for each machine while the document has
more than one; 0 follows the tool's own number. MCP: `set_tool_number` with
`setup`.

**Dropped.** Numbers for each setup: two setups on one machine are one tool
table. An import keeps its rules for the tool's own numbers.

**Cost to change later.** Medium: a file key and a version step.
