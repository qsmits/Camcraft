## #535 - A wire cut takes its start hole and first tabs from the setup (flow slice 52d)

**What was decided.**
1. A die (a punch) without a start pick takes the one start hole of its
   setup that stands inside (outside) its one closed profile: the page
   copies its X Y into the operation's own start pick (a draft edit;
   Apply or Generate stores it as one undoable command, and an older build
   posts the same program) and says "= start hole 1, Drill1 of Setup1" (or
   "= start hole 1" without a tie). None or several holes on that side:
   nothing is guessed; the Geometry group says so, and with several it
   lists them to choose from. An open run takes no start hole. The
   stock's outline is no profile: only a picked profile or the part is
   read. The start holes and the profile are compared in the same plane
   coordinates (the setup's part frame as the world states it).
2. "Hold with tabs" states, all changeable: one tab; the width 0.1 ×
   the plate thickness (top less bottom), within 1 to 5 mm, to 0.1 mm
   (a 20 mm plate: 2 mm), with the result line "= 0.1 × thickness 20.000
   → 2.000 mm"; the main cut's condition for the cut-off (the command door
   wants the cut-off on the main cut's offset; the machine file has no
   cut-off role); and one position in the middle of a long straight side
   (at least 0.8 of the longest), the one farthest from the start. A
   thickness or profile that cannot be read leaves the width at 1 mm and
   no position: those are asked at their fields.

**Why.** Caller's walk of the joined build: a new Wire Contour failed with
"no start hole is stated" while the setup stated one, and a tab asked for
five separate statements. Proposals that land in the operation's own
fields keep every refusal of the door and the generator as it is.

**Considered and dropped.** Taking the start hole at creation (the new
operation has no picked profile yet: its source is the stock until a
chain is picked); a width rule of twice the wire diameter (too weak to
hold a heavy slug in a thick plate); a viewport click to choose among
several holes (the list does it; the viewport pick is a later slice).

**Cost to change later.** Low: the rules are `operation/wire_defaults.rs`
(the share and bounds are constants), the page calls them.
