## #8151 - Another tool on an operation keeps the surface speed and the feed per tooth

**What was decided:** (owner, 23 Dec) when an operation gets another tool:
- a typed spindle speed is a typed surface speed (Vc): it stays, and the
  rpm is calculated for the new diameter, held to the machine's range;
- a typed feed keeps its feed per tooth (a Drill: its feed per revolution),
  also when it was typed in mm/min. The feed is calculated for the new
  number of flutes and the speed that posts, held to the machine's maximum;
- on top of that a limit (coordinator, 25 Dec): a typed feed, and each other
  feed that was typed, can go down by this rule, but it is never raised above
  the larger of the number that stood there and the new tool's own feed at the
  speed that stands. A 10 mm mill with a typed F2900 gave a 6 mm one F4750,
  0.125 mm per tooth where it states 0.047; now F2900 stays;
- when the new tool cannot take that feed per tooth (the chip table of
  #8151), its own is taken, never a higher one;
- the typed stepover of a Face is a share of the cutter and keeps that share;
  one that nobody typed is the new tool's own;
- the page and the status line say what stayed: "Vc 120 kept: 6366 rpm".

**Taken unattended, inside that rule:**
- A feed that nobody typed becomes the new tool's own. With a typed speed it
  is the feed per tooth of the new tool at the speed that stays, as after a
  change of material (#8143). An earlier form of this change kept the feed per
  tooth of the old tool there: a 10 mm tool with a typed S4000 gave a 6 mm tool
  four times its own feed per tooth, and without a stated material no chip
  table stops that.
- The other cutting feeds that the operation states (plunge, ramp entry,
  finish, boundary) go the same way. Retract and "Auto" feeds do not move.
- A tool that states no flutes: the feed per revolution stays, and the words
  say "/rev".
- A tapping cycle (its feed is pitch x speed), turning, and a tool without a
  spindle are not touched by this rule.
- Typed stepdowns and stepovers: `8143-typed-numbers-are-remembered.md`.

**Why:** the same rpm on another diameter is another cut: S3820 of a 10 mm
end mill is Vc 120, and Vc 72 on 6 mm. The same mm/min with half the flutes
is twice the chip.

**Several tools after each other:** each change takes the number as it stands;
the operation does not remember the first one. So a typed F2900 that a 6 mm
tool held back is F1771 on the first 10 mm tool again, not F2900: the feed per
tooth of the 6 mm tool. It can end lower than it began, never higher (but for the rounding of whole
numbers). An undo
gives the typed number back.

**Dropped:** storing Vc and feed per tooth in the operation. It would change
the file format; the operation keeps its rpm and mm/min, so saved projects
load and post as they did. The cost is whole-number rounding: a change to
another tool and back can end a few rpm beside the first number.

**Cost to change later:** one function (`app/src/tool_change.rs`), with its
table in `app/tests/tool_change.rs`.

**A typed feed over the feed per tooth of the new tool:** the number stays, and
the page says it beside the cutting data: "0.076 mm/tooth, EM-0600-4FL states
0.047". It is a note: it changes no number and stops nothing. It reads the
tool's own feed and speed, so it also speaks where no material is stated and
the chip table cannot. A tool without a feed or a speed gives no note.
