## #8151 - One function gives the speed and the feeds of an operation

**What was decided** (owner, 23 to 26 Dec): each of the speed, the feed and the
plunge feed is typed, or it follows.

1. What follows is calculated anew at each change, from the tool as it is, the
   material of the setup, the speed that stands and the limits of the machine.
   It is never a stored number that is compared with an old one.
2. Under a typed speed a feed that nobody typed is the feed per tooth of the
   tool at that speed, also at the moment that the speed is typed.
3. A typed speed keeps its surface speed, a typed feed its feed per tooth. Both
   count from what was typed, not from the number that a change left. So a feed
   does not shrink from change to change, and the first tool gives the typed
   number again. A typed feed can go down. It goes above the typed number only
   with another tool, and never above the own feed of the tool that is there.
4. The limits of the machine hold for every number: across to X and Y, down to
   Z, a cut that can drive Z to the slowest of the three. That includes a drill.
5. A Drill and a Thread get at most what their tool states, also where their
   speed is typed: the post refuses more. A tapping cycle feeds at pitch x speed
   and is not touched.
6. Another setup with another material (a move or a paste) is a change of
   material. An edit of the tool, "Use suggestion" and another machine reach
   each operation that is made for them: what follows is calculated anew, a typed
   number stays, but for rule 8. The operation then reads out of date, and one
   undo takes all of it back.
7. A number without a mark, in a project of before, counts as typed. It moves
   only when the user changes that operation itself (its tool, its material, its
   setup), never because of an edit beside it. Nothing runs when a file opens.
8. Where the program lowers the speed that posts (a tool that is held to the maximum
   of the machine, "Use suggestion"), every feed goes down with it, typed or not, and a line
   names it. Where a person types a speed, a feed that nobody typed follows and a
   typed one stays. A typed feed is never raised above the last number typed, and a
   rounding never raises a feed per tooth.

**Where:** `app/src/operation/numbers.rs`. A new operation, another tool,
another material, another setup, a paste, a typed speed and the operation page
ask it. The command history asks it for each operation that a command did not
touch itself but whose tool, material or machine the command changed
(`app/src/commands/follow.rs`): thus a new command cannot go round the rule.

**Taken unattended, inside those rules:**
- A typed number lands as it is typed, also over a limit of an axis, and it stays
  there under another machine: the post names it, as before. The next change of the
  tool or the material holds it.
- Another machine alone lowers no speed that posts: the tool still states S12000,
  the path stays fresh (#1241) and the post names the speed. So a typed feed stays
  there. It goes down when the hold of the tool lowers the speed that posts.
- When the program raises the speed again, a typed feed goes up with it, at most to
  the typed number.
- A feed that is made from another one is a whole number of mm/min, rounded down.
  Under 1 mm/min nothing is made up: the edit of the tool is refused, and the post
  names an operation that comes there in another way (a post writes whole mm/min).
- A new typed value ends the record of the old one, also for the finish, boundary,
  ramp and entry plunge feeds, which have no mark.
- A machine that does not run an operation (a lathe under a pocket) moves no
  number of it: the post names the operation, and the first machine finds it as
  it was.
- A tool that is edited is held to the speed of the machine (#6878). Its feed goes
  down with it, in the tool and in each row that is held, by the function that a
  tool from the catalog has (#6537, `held_feed`). A feed that is typed counts with the
  speed beside it, one that the edit leaves alone with the speed of before. So a
  typed speed over the machine does not lower a feed that the tool can take, and
  does not raise the feed per tooth. A tool that is added is held with the row of
  the material that is in force.
- "Use suggestion" states the main feed. Each other typed feed goes with the speed
  and keeps what it was typed for.
- A step that a row gave goes with its tool and its material, also in a Face and a
  Multi-Axis Rough.
- When the speed is typed, a typed feed stays as it stands and is typed for that
  speed from then on.
- On the tool that it was typed for, the typed number is the most that a feed
  can be: a faster material does not raise it.
- With another tool, a typed feed over the chip table of the stated material
  gives way to the own feed of that tool, with a line. On the tool that it was
  typed for, the check of the post judges it, as before.
- The other feeds that an operation states (ramp, entry plunge, finish, boundary)
  follow the rule of a typed feed. Retract and "Auto" feeds do not move.
- A tool without a stated number of flutes: the feed per revolution stays.
- The typed stepover of a Face is a share of the cutter and keeps that share.
  Other typed steps: `8143-typed-numbers-are-remembered.md`.

**In the file:** beside the marks of #8143 an operation has, for each typed
number that a change moved, what was typed and for which speed and tool
(`origins.stated`). An older build ignores it, and no program depends on it: no
version bump.

**Why:** the same rpm on another diameter is another cut, and the same mm/min
with half the flutes is twice the chip. A feed that is left from another tool
breaks the new one, and without a stated material no check stops that.

**The catalog:** thirteen shipped milling cutters stated more than the top of
our own chip table for aluminium, four of them more than the post accepts there.
They state the top of the table now (`assets/tools/SOURCES.md`). Thus a new
operation with a shipped tool is not refused for its feed in any material.

**Dropped:** to store the surface speed and the feed per tooth in place of rpm
and mm/min. It would change the file format, and saved projects would post other
numbers.

**Cost to change later:** one function, with its tables in
`app/tests/tool_change.rs` and `app/tests/number_doors.rs`.

**A typed feed over the feed per tooth of the tool:** the number stays, and the
page says it beside the cutting data: "0.076 mm/tooth, EM-0600-4FL states 0.047".
It is a note: it changes no number and stops nothing, and it also speaks where no
material is stated. A tool without a feed or a speed gives no note.
