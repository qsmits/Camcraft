## #8151 - The speed and the feeds of an operation follow the tool, the stock and the machine

**What was decided** (owner, 23 to 28 Dec). It replaces the rule of 27 Dec that no number goes
up outside of the open page.

1. **A number that nobody typed follows** the tool, the material of the stock and the machine,
   up and down, also outside of the open page: an edit of a tool or a row, another material,
   another tool by a command, a move, a paste, another machine. The speed and the feeds come
   together, from one source: the row of the tool for the material, else the suggestion for a
   shipped tool, else the general values of the tool.
2. **A typed number never goes up by itself.** With another tool it keeps its surface speed and
   its feed per tooth, and under a lower speed a typed feed goes down with it. It goes up only
   when the user types it, by "Use suggestion", or by Undo.
3. **Any doubt who gave a number counts as typed:** no mark, two marks, a mark of an older
   build, and a mark beside a number that its source does not give. The last one is worked out
   at the change itself: the stored number is compared with what the tool, the material and the
   machine gave until then (`landing::proven`). A mark that its number does not bear out is
   taken away, so a later change does not trust it either. This holds for the speed, the feeds
   and the steps, outside of the page and on it. A number that an agent, a script or
   a recipe states is typed.
4. Each such change is one undo step with the command, the path is out of date where a number
   moved, and the status line and an agent (`moved`) get what moved: "Contour1 S1500 F120 to
   S5800 F3000". Opening a file changes nothing. A posted file stays as it is.
5. Tools can be tried on the page. Each try is worked out from the operation as it is stored,
   what was typed on the page, and the document of now (tools, rows, machine). Nothing of an
   earlier try is kept. When something else gives the operation other numbers, the tries are
   over and those numbers stand.
6. "Use suggestion" gives the speed and the feed to this operation alone, in one undo step.
   Nobody typed them (owner, 28 Dec): with another material the operation takes what its tool
   gives, else the suggestion again for a shipped tool, else the general values with the
   warning. An edit of the tool in the same material makes the suggestion again. The tool and its other operations keep their values. "Save in the
   tool" is the only button that writes the tool; its operations then follow it by rule 1.
   A turning operation takes its surface speed from the tool (G96), so without a speed of its
   own it has only "Save in the tool". The suggested feed of a hole cycle is held to the feed
   that its tool states, because the post refuses more; the page shows that feed, and a note
   names the whole one. The MCP tool `apply_cutting_data` writes the tool, as before.
7. Another machine is a change too: its limits hold what nobody typed, up and down. It leaves
   what the user typed, and the post names what is over (#1241); the next change of the tool
   or the material holds it. Generate takes the numbers that stand.
8. A tool states a speed and a feed per tooth: where its speed alone is given, its feed
   follows, up and down. A speed and a feed that are given together are one pair. It is held
   as a pair to the machine of each setup that runs it. Where an edit leaves the feed as it was
   ("Hold feed"), the feed stands, and never at more for each tooth than the tool had.
9. A Drill and a Thread get at most what their tool states: the post refuses more.
10. The maximum chip load that a tool states (#6137) holds each feed that the program gives.
   A typed feed over it stays, and the post names it: a warning, and a refusal over two times
   the maximum. A tool that states a maximum and no number of teeth cannot be judged: it gives
   no feed above the start value of the kind. Only a lathe tool is exempt, by its kind. A tap
   is judged by the feed that it runs, its pitch at each turn, also where the cycle is Auto.
11. A feed that nobody typed and that is made from the cutting feed is at most its share of
   the cutting feed that runs, also where the user typed that one, and never more than the
   tool gives, rounded down. It follows up and down.
   F200 typed with a tool of F3000 plunges at F50, not at F750.

   | Feed | Where it comes from | Share |
   |---|---|---|
   | Plunge | a stored number | a quarter |
   | Return of a Trochoidal slot (over the cut floor) | a stored number | two times, and F2400 at most |
   | Ramp and helix entry, finish, boundary, return of a 2D Adaptive | empty: the cutting feed itself, when the path is made | 1 |
   | Entry plunge | empty: the plunge feed | that of the plunge |
   | Lead-in | a percentage of the cutting feed, when the path is made | the percentage |

   Not touched, with the reason: a Drill has one feed, and the post judges it by its tool. A
   tap feeds at its pitch. The tool of a Thread states its feeds. A lathe operation feeds for
   each turn of the work and takes no number of the tool. A Slot Undercut takes no feed of its
   tool: both of its feeds are start values that the user sets, and it goes down beside the
   part. A retract is a rapid or a typed number.

12. **What was typed is kept and never worked out again.** Each typed feed (cutting, plunge,
   finish, ramp, entry) has the feed for each turn and the teeth of the moment when it was
   typed, and a typed speed its surface speed (`origins::Chip`). What runs is the lower one of
   the number that stands and of that chip at the teeth and the speed of now. The number that
   stands is the ceiling. It never comes from a lowered number: F600 at S5800, then S1500 F155,
   S5800 F155, S1500 F155, not F40. A copy takes it along. It counts only beside the number that
   it was stored with; a number without one is typed for the tool and the speed of now.
13. **No program has a feed under 1 mm/min.** A post writes whole mm/min, so it would be F0 or
   more than was meant. The post refuses it by name, whoever gave it: each feed that the
   operation states, and each that its path runs.

**Limits are ceilings.** The number that stands, the machine, what the tool of a Drill or a
Thread states, and for a feed that was typed on another tool the chip table and the maximum
chip load: over one of these two the own feed per tooth of the tool counts.

**Where:** `app/src/operation/landing.rs`. `at` works the numbers out. `follow` takes the marks
that hold and asks `at`; the command history asks it for each operation beside which a command
changed something (`app/src/commands/follow.rs`), so a new command cannot go round it. The page:
`app/src/tool_change/page.rs`. In the user interface the parameters and the speed of the draft
have no other setters than those of `ui/src/op_draft_typed.rs`, which take who gives the
number. The compiler refuses another way.

**A shipped tool without values for the material** (owner, 23 Dec): it runs the suggestion at
once, speed, feed and plunge feed, inside the limits of the machine
(`operation/shipped_start.rs`). It goes into the operation and never into the tool. Shipped is a
tool whose cutter, general values and shipped rows are as in the catalog and that states its
own material. The raise for a thin chip of an adaptive cut is left out: the entry of such an
operation cuts at its full width with the same feed. The user's own tool keeps its general
values, with a warning and "Use suggestion".

**The material is on the stock alone** (owner, 28 Dec): the operation page has one quiet line on
the values that run, and a click on it shows the stock. A setup that takes over the stock of an
earlier setup reads the material of that stock each time (`stock_material::of_setup`, also for
the checks of the post); its stock page shows it read-only. Nothing is copied: a stock of its own
keeps its word for the day that the setup goes back to it, and a setup without a stock has the
material too. A project of before in which such a setup ran another material keeps it there until
the next pick, and the stock page says it. Which stock it is, the simulation says: a copy of the
datum that no operation uses is passed. Where the two readings differ, or a setup keeps its own
material, the file says `block_material` for the setup and has version 116, because an older
build would post another speed or lose the word; each other file keeps its version. The material
of the document (`set_work_material`, the key of the file) stays: it reads as that of a stock
that states none, and the first pick writes it on the stock.

This replaces two rules for the feeds that nobody typed. #9632 lets a feed only go down where
another command changes the material, because the document did not say who gave it. The marks say
that now, so such a feed goes with the tool, up and down, and a typed one keeps its feed per
tooth. #9636 gives a face to size the feed of its tool; a feed that nobody gave has the mark of the
tool there too. The feed per turn of a turning insert (#9631) stays as it is: its start value
only goes down.

**Taken unattended, inside those rules:**
- The speed goes with the feed: a shipped tool gives its suggested speed only to an operation
  whose feed nobody typed. An operation that ran the suggestion and got a typed feed follows
  with its speed.
- "Clear" of the operation's own speed, and `spindle_rpm: null`, state the speed of the tool.
- A tapping cycle and a lathe operation run the speed of their tool and take none of their own
  (#5172), so another material raises it, as before. The feed of a tap is its pitch times the
  speed that really runs.
- The steps are no matter of this rule: one that nobody typed follows the tool and the material,
  a typed one stays.
- A typed number lands as it is typed, also over a limit, and the post names it, as before.
- Under 1 mm/min nothing is made up: the edit of a tool is refused, also a speed alone.
- A mill in a Drill operation gets no suggestion: the drill table does not speak for it.
- The warning that a tool has no values for the material stays beside typed numbers.
- A machine that does not run an operation (a lathe under a pocket) gives it no limit; the post
  refuses that pair of machine and operation by itself.
- A tool that is held to the machine (#6878) keeps its feed per tooth, by the function that a
  tool from the catalog has (#6537, `held_feed`).
- "Use suggestion" states the cutting feed: a plunge feed that nobody typed is a quarter of
  it, and a typed plunge, ramp or entry feed above it comes down to it. The words name the suggestion only where it raises a number that they list; else
  they say "(type it)".
- The other feeds that an operation states (ramp, entry plunge, finish, boundary) follow the
  rule of a typed feed. Retract and "Auto" feeds do not move.
- A tool without a stated number of flutes: the feed per revolution stays.
- The typed stepover of a Face is a share of the cutter and keeps that share on the page.
- Each number of a cut recipe counts as typed: somebody saved it.

**In the file:** the marks of #8143, and `typed_for` beside them (point 12). An older build ignores both and posts the same numbers.

**Why:** the same rpm on another diameter is another cut, and the same mm/min with half the
flutes is twice the chip. A mark alone cannot be trusted for a rise: seven times a door left a
wrong one. So the mark must agree with its number, and a disagreement never raises anything.

**The catalog:** thirteen shipped milling cutters stated more than the top of
our own chip table for aluminium, four of them more than the post accepts there.
They state the top of the table now (`assets/tools/SOURCES.md`). Thus a new
operation with a shipped tool is not refused for its feed in any material.

**Dropped:** to copy the material to each stock of a block (it destroyed the setup's own word);
one chip for all feeds of an operation; a cache of the tries; the rule of 27 Dec that nothing goes up outside of the
page, which left aluminium at the feed of steel.

**Cost to change later:** one function, with its tables in `app/tests/never_up.rs`,
`app/tests/tool_change.rs`, `app/tests/number_shares.rs` and `app/tests/number_doors.rs`.

**A typed feed over the feed per tooth of the tool:** the number stays, and the
page says it beside the cutting data: "0.076 mm/tooth, EM-0600-4FL states 0.047".
It is a note: it changes no number and stops nothing, and it also speaks where no
material is stated. A tool without a feed or a speed gives no note.
