## #4680 - Refuse an arc when its start is unknown

**Decision.** Use the stated `StartX`, `StartY` and `StartZ` as the stream
start and apply the existing micrometre lattice rule to it. A known short
arc that collapses on the lattice becomes a feed. A stated full circle
still has matching unrounded in-plane ends and keeps its arc record.
With an unknown start, write a counted `WARN` and omit the arc.
Document preview reports the warning and returns no program. The app
refuses before writing or staging NC. The standalone `post` command
also refuses this warning before writing NC, and still logs ordinary
warnings as before.

**Why.** The baseline in #4680 shows both a first short arc and a short
arc after a touch becoming full circles on Fanuc. A touch stops at the
actual trip rather than at `EXPECT`. A retreat moves relative to that
trip. A protected move commands an endpoint, but a post's alarm check
can accept a stop within a tolerance. None proves the exact start needed
to choose an arc or a straight replacement.

**Alternatives.** Using nominal probe coordinates or assuming a full
circle from rounded equality can hide a wrong path. Replacing every
unknown-start arc with a feed can also change a valid path. To permit
such an arc later, the stream would need to establish its start before
the arc, or carry enough information to prove and post the intended
motion without that position.

**Follow-up after pre-review.** One rule (`post::arc_start`) now serves
the writer and the engine. After a touch, retreat or guard, the start
stays unknown until an absolute move or cycle gives all three axes. A
later `StartX`, `StartY` or `StartZ` does not end that state, in the
same section or in a later one: a parameter moves no tool. The engine
applies the same rule to each parsed arc. A saved or hand-written
stream therefore cannot post an arc that the writer refuses. The engine
writes the same counted warning and omits the arc, so the standalone
`post` command refuses before it writes NC. Dropped: a check in the
standalone command only, because the app and the preview also post
parsed text through the engine.
