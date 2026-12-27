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

**A machine change never changes a T number without a word.** A mount that
changes the number of a tool that the setup uses records it on the tool, in the
same undo step ("Setup2: T12 is T2 now"). The Issues row stands, also in the
saved file, until the user says that the number is right, types another one or
mounts the old machine again. An operation that goes to a setup on another
machine is recorded and asked in the same way. It is a review row and does not hold the
post; the checklist of the setup and each posted file name it as a warning. A
copy of a machine (Save as in the machine editor) takes over the numbers that
are stated for its original, in the undo step of the mount. The app knows a copy
in the session that made it; a file from elsewhere gets the row instead. A
number for a machine that no setup uses stays visible in the tool editor and can
be cleared. A copy that a setup is on already
takes no number over: the setup that comes to it asks instead.

**One Apply of the tool editor is one undo step.** All of it lands or none of
it, and the numbers are judged as they stand together.

**A tool table has one tool for each T number.** The table is the one of the
active machine. A tool that runs on other machines only gives way to the tool
that has its number there, and the export names it. Two tools that stand on that
machine with one number refuse the table by name.

**File.** The keys `numbers_on` and `numbers_moved` on a tool step the project
version above every other step. An older build ignores an unknown key and
would post the tool's own number, which can load another tool, so it must
refuse the file. **Open point:** the number of the step is 909, a number that
every build refuses as newer, so that no build reads the keys wrongly. The
final number is taken when the step reaches its place in the plan. A project
that states no number keeps the version it had.

**Readers without a machine.** The NC simulation does not know the machine of a
program. This holds in a document that states a number on a machine; without one
it maps the tools as before. A number that is two tools on two machines is not mapped, and the
reason names both; the tool map of the caller decides. The controller tool
tables are written for the machine of the active setup.

**Screen.** The tool editor has one row for each machine while the document has
more than one; 0 follows the tool's own number. MCP: `set_tool_number` with
`setup`.

**Dropped.** Numbers for each setup: two setups on one machine are one tool
table. An import also takes no number that a tool has on a
machine: it refuses it by name, or renumbers when the import renumbers.

**Cost to change later.** Medium: a file key and a version step.
