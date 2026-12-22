## #5489 - A new machine keeps the operations that do not fit (flow slice 43b, D31)

**Decided.** A machine that leaves an operation or the post of the setup unfit
asks before it is mounted, from each place where a user picks one: the
Machines window, "Load other…", a dropped machine file, and the machine type
button. The question names the operations and the post. A machine that fits
everything is mounted without a question; the machine type button asks as
before when the setup has any operation.

After "Change" nothing is deleted. An operation that does not fit keeps its
place and each value, reads Refused, and holds the post. Its Issues row says
"Pocket big: a lathe cannot run it." with "Move to another setup…" and "Choose
machine". A machine that fits clears the cause.

**The post in the question** is the one that the setup has after the mount: a
machine that names its post brings it along (`machine_modes::mount_findings`).

**Not covered.** "Clear" of the machine, and an edit of the kind in the machine
editor, do not ask. The commands and MCP do not ask; the post gate is the guard.

**Cost to change later.** Small.
