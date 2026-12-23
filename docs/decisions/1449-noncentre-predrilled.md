## #1449 - a tool that is not centre-cutting goes down a proved pre-drilled hole

**Decided.** On the 2D ladder (2D Pocket, 2D Adaptive, Slot), a flat end
mill that is not centre-cutting now takes a proved pre-drilled hole as a
centre-cutting one does: one straight plunge at the hole centre on each
level the hole is open to. The plunge law's guard is not asked for that one
plunge (`predrilled::proved_open`: a hole handed to the ladder, centred
exactly at the plunge, open to the plane). Every other plunge of such a tool
keeps `Motion::over_stock`: a plunge in air still skips the guard, and a
plunge into stock still meets the law. A typed entry point
(`predrilled_point`, the user's "the hole exists") is NOT taken by a tool
that is not centre-cutting: the asked entry stands with a named note
(`TYPED_HOLE_NOT_CENTER_CUTTING`).
Under "pre-drilled only" the typed point is left out the same way, and the
levels are judged by the drilled holes alone (no drill ahead: the existing
refusal).

**Why.** The proof of a drilled hole (`predrilled_entry::proved_holes`)
already opens the tool's whole disc plus 0.1 mm clearance a side down to
the hole's floor, read on the stock that the program ahead leaves. A plunge
there cuts no material, at the centre or at the rim, so whether the tool
can cut at its centre does not matter. The plunge law reads only this
path's own cuts; it cannot see the hole, so it refused the plunge, and the
pocket stood down to a helix into solid stock (the reading on #6483). A
typed point has no such proof: if the user's word is wrong, a centre-cutting
tool makes one legal plunge, but a tool that cannot cut at its centre would
feed into solid, and the stock simulation judges centre-cut plunges only in
the thin-stock zone, so nothing would catch it (Prime Directive).

**Dropped.** (1) Giving `plunge_law` a list of open holes: every caller of
the law would carry an input that only the pre-drilled entry uses. (2) A new
`Descent` variant for the hole plunge: more match arms across the ladder for
the same effect. (3) Taking typed points for such a tool on the user's word:
unsafe when the word is wrong.

**Not in this PR.** 3D roughing (`machining3d/predrilled.rs`) keeps its own
"not centre-cutting" stand-down; it stays open on #1449.

**Cost to change.** Small: `proved_open` is one function and one call in
`descent::push`; the typed-point rule is one branch in
`predrilled_typed::with_typed`.
