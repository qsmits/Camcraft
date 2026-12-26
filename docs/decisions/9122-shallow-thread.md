## #9122 - Thread: a thread whose helix does not go below the top of its hole or boss is refused by name

**What was decided.** The validation of the thread mill refuses a feature
whose helix does not start at least 0.001 mm below its top. The helix starts
at the lowest height of the tool tip plus the climb of the lead-in arc: a
quarter of the lead in a hole, less beside a boss. The refusal states the
depth, the lead, the climb, the least depth that cuts a part of a turn and the
depth of one whole turn.

**Less than one whole turn.** A thread that passes the refusal with less than
one whole turn below its top is cut, and a note of the path says how much of a
turn it has and which depth has a whole one. Without the note, a hole at the
least depth has 0.4 degrees of thread and nothing says so. One note stands for
the operation: it names the shortest thread and counts the others. On a through
hole the turns count in the plate alone; a plate thinner than the lead gets no
depth, because no depth gives it a whole turn.

**Why.** Such a thread posted a program that turns in air only. The operator
got a hole without its thread, and no finding said so.

**Read at the tool tip.** The planner puts each height at the tip, and so do
the refusal and the note. The lowest tooth stands higher (half a pitch on a
common multi-form mill), so the thread on the wall is shorter by that height,
and a thread a little over one turn at the tip gets no note. No tool record
states the height, so the two messages say it in words. A limit at the tooth
needs that value on the tool first.

**The 0.001 mm.** It is the last digit of a posted millimetre coordinate. A
helix that starts less than that below the top can post as a helix on the top.
An inch program has steps of 0.00254 mm, so there a thread at the least depth
can still post on the top. It has less than one turn, so the note names it.

**The break-through counts.** The depth of a through hole goes to the lowest
height of the tip, so a thin plate with the default break-through is threaded
as before.

**Dropped.**

- A note in place of the refusal: the program makes no thread, so it is wrong
  output, not a hint.
- To start the helix at the floor, with the lead-in arc below it: the tip then
  goes below the floor of a blind hole.
- To refuse a thread with less than one full turn: a short thread can be
  wanted, and the issue sets the limit at the top. It gets the note.

**Saved projects.** Each Thread takes a new scoped salt in its stamp
(`stamp_9122.rs`). Its saved path reads Stale one time and does not post until
it is generated again. The depth of a thread is known only at generation (a
stated bottom, a step, the break-through, the pitch of the mill), so the salt
does not try to find the shallow ones. The stamp of the Thread in the example
`2d/hole-work` is renewed; its program is the same.

**V2.** The V2 Thread of #8937 is not on `main`. It calls the same
validation, so it refuses the same threads when it merges. The note is made by
the planner of today (`thread_mill`), so V2 must ask `short_note` itself.

**Cost to change later.** Low: `thread_depth_law.rs`. A looser limit needs no
new salt; a stricter one does.
