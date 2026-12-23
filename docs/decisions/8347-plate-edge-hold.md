## #8347 - a tab that joins a punch only to a sliver at the plate edge holds nothing

**Decided.** The wire slug law reads the stock's outline at each judged
height. Besides the pieces inside the cut's closed outline (the law as
before), a piece of material is freed when the kerf parts it from the
clamped plate. The clamped plate is the piece of the stock, after every
kerf, that keeps the most of the stock's outline (a band 1 mm deep). A
piece is joined to it only by a link wider than `LINK_MIN` = 0.04 mm (a
morphological opening by half of it: a neck of 0.04 mm or less parts). A
tabbed main cut that frees such a piece is refused with the same finding
and words as any tab that does not hold (TabsDoNotHold), so the post
refuses by name. A job with no stock section keeps the law as before,
and the wire clause line says "the plate edge not judged: no stock
stated" for a tabbed hold.

**Why.** The issue's punch posted with "held true" while the tab held it
only to a loose sliver. The clamps hold the plate at its outside; what
the cut parts from it drops, enclosed by the cut or not. The piece with
the most outline is the plate the clamps can reach. When the cut splits
the plate into two pieces that both reach the outline, the smaller one is
read as dropping: a refusal, never a silent claim.

**Owner question (provisional).** `LINK_MIN` = 0.04 mm is a value of our
own: main had no thinnest-link value in the slug law. The owner sets the
real value (a material, thickness and wire question); the tests sit on
both sides of it (0.03 mm parts, 0.05 mm joins).

**Dropped.** Taking the largest piece as the plate (a punch can be larger
than the frame left around it); counting a touch of the outline as a
hold (the sliver touches the plate edge too); a new finding with its own
words (the brief asked for the words main uses for a tab that does not
hold). The finding's hint ("place them on the cut that encloses it") does
not name the plate edge; a later change can add a plate-edge hint.

**Cost to change.** `LINK_MIN` and the band depth are constants in
`crates/sim/src/verify/wire/plate.rs`; the tests name both sides of the
link.
