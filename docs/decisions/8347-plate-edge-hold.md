## #8347 - a tab that joins a punch only to a sliver at the plate edge holds nothing

**Decided.** The wire slug law reads the stock's outline at each judged
height. Besides the pieces inside the cut's closed outline (the law as
before), a piece of material is freed when the kerf parts it from the
clamped plate. The clamped plate is the piece of the stock, after every
kerf, that keeps the most of the stock's outline (a band 1 mm deep). A
piece is joined to it only by a link of steel wider than the least link
(a morphological opening by half of it: a thinner neck parts). The least
link is the diameter of the operation's cutting wire (the owner's
decision, last delta below; first written as 0.04 mm). A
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

**Owner question - closed.** Main had no least-link value in the slug
law; the first commit used 0.04 mm of our own. The owner decided: the
least steel that holds is the diameter of the operation's cutting wire
(last delta below).

**Dropped.** Taking the largest piece as the plate (a punch can be larger
than the frame left around it); counting a touch of the outline as a
hold (the sliver touches the plate edge too); a new finding with its own
words (the brief asked for the words main uses for a tab that does not
hold; the delta below gives the plate-edge case its own words).

**Cost to change.** The least link is one function, `link_min`, and the
band depth one constant, both in `crates/sim/src/verify/wire/plate.rs`;
the tests name both sides of the link.

**Delta (second commit): the finding names the plate edge.** When the
plate edge parts the strip, the finding (`TabsDoNotHold` with `edge`)
reads "the main cut runs off the plate at Y-10.100: the tab holds only a
loose strip near X.. Y.. at Z... Put the tab on a side with more plate
behind it, or use a bigger plate". The side is read from the geometry:
the stock outline's sides that the loose piece stands on (within 2 um).
One side along X or Y gives "at Y<v>" or "at X<v>" (3 decimals, as the
other findings); one of each gives "at the plate corner X<v> Y<v>"; a
slanted side, or two sides along the same axis, gives "at its edge". A
piece that the cut's closed outline frees (the enclosing case), or one
that stands on no outline side, keeps the old words ("place them on the
cut that encloses it"). Dropped: naming the plate edge in the verdict's
held line (it holds nothing to name there) and a separate finding kind
(the post and the UI already list this one by name).

**Delta (third commit): the review's three follow-ups.**
- *Earlier contours (P1).* The verify of a Wire Contour now takes the
  cuts of the earlier Wire Contours of the same setup (program order,
  not suppressed) out of the stock before the slug scan: each one's
  path swept by its widest kerf offset, with all that kerf encloses
  (the piece it freed has left the plate). An earlier contour the laws
  cannot read this way (a taper or a 4-axis cut, no path, no condition)
  is not taken out; the wire line says "not judged against the other
  contours in this plate: <name> (<why>)", and adds "look at it: its
  wire path comes within <d> mm of this one" when the two wire paths
  come nearer than 1 mm. A note, never a refusal: the review asked for
  that. Dropped: sweeping a tapered cut at each height (more code than
  this slice; the note says what was not judged). Not done: a second
  setup that carries the stock of the first still reads its own stated
  stock here (read, not run, by the review).
- *Scrap (P2).* A piece the plate edge parts is the cut's to hold only
  when it carries the product or lies in what the whole cut encloses
  (the punch, or a die's slug). Any other such piece is scrap: it is
  not a refusal and not a freed slug, and the wire line names it ("a
  scrap of N mm² near X Y drops where the kerf meets the plate edge -
  it holds none of the part"). The bar of the review (a 20 mm punch
  from a 20.4 mm bar, the end piece drops) now holds and posts. Whether
  a large scrap should block is the owner's.
- *The punch is no plate (P3).* The plate is chosen from what stays
  outside the whole cut's filled outline: the outline band inside it
  does not count. A stock box equal to the part, or up to 0.3 mm larger,
  leaves nothing outside the cut, so nothing holds the punch: refused.
- The least link stayed 0.04 mm in this commit (the next delta sets it).
  With the earlier cuts taken out, a third die work that cuts a die
  opening again (the agie die-group test's "three die works") is now
  refused first by the slug law ("frees no material") instead of the
  die-group law; both refuse, and the test takes either.

**Delta (fourth commit): the Issues row of a tab that does not hold.**
The post-hold row of a wire tab refusal (both wordings) offers "Open
Tabs": it opens the operation at the wire page's Tab positions row (the
existing field-find Fix), not the post. Every other post refusal keeps
its button. The refusal still shows only once the Post dialog is open:
running the hold law with the background checks after Generate was not
taken in this slice. The per-operation hold is recomputed for every
operation at every document edit on the UI thread (the frame-cost law),
and the wire laws slice the model and the stock at up to nine heights
and run polygon booleans at each, now also over the earlier contours of
the plate - for a real contour that is far from free. It wants its own
background job, keyed like the Post dialog's hold job.

**Delta (fifth commit): the least link is the cutting wire's diameter -
the owner's decision.** One law in one place, `verify::wire::link_min`,
which the 53c work can call: the least steel that holds a piece is the
diameter of the operation's cutting wire (the condition's wire, given as
`WireJob::wire_diameter`). It applies alike at the plate edge, a pocket
mouth, a neighbour contour and the tab itself. A wire diameter that is
not stated or not positive is not judged at a guess: the slug law says
by name that the least steel is not known (an unreadable finding, as for
any missing input), and the post refuses. When too thin a link joins the
piece, the finding measures it (the widest opening that still joins the
piece to the plate, by halving) and says both numbers: "0.050 mm of
steel is left, at least 0.250 mm is needed (the cutting wire's
diameter)". A piece the kerf parts outright keeps its own words. A tab
whose stated width is under the wire's diameter is refused by name at
generation (the generate command); the command door that creates or
edits the operation does not read the wire's diameter, so it is not
refused there. The earlier 0.05 mm "held" pin is now refused.

**Delta (sixth commit): the second read.**
- *A cut that frees nothing because an earlier cut took the piece out
  (A).* A die opening cut twice (the rough, then a second operation on
  the same rim of a plate model) used to be refused with "frees no
  material". When the earlier cuts were taken out and the same cut on
  the stock as drawn would free a piece, the verdict drops that finding
  and the wire line says "the piece it encloses was already taken out by
  an earlier cut". A cut that frees nothing for any other reason stays
  refused. Dropped: a new verdict field (the module is at its line
  budget; the line reads it from a closed cut that frees nothing with
  no finding, which no other path leaves).
  **Withdrawn on 24 Dec (#8360):** main refuses the second cut of an empty
  opening, and no check of ours is looser than main. It is refused again.
- *Setups (B).* Earlier contours are matched by the setup they machine
  in (`program_entry::effective_setup`), not by the name they state: an
  operation made before the first setup existed states none.
- *A frame thinner than the wire (C).* The plate is looked for only in
  the steel outside the whole cut, opened by half the least link; the
  piece of the rest that holds it is the plate. A stock box 0.46 to
  0.57 mm larger than the part all round (a frame of 0.13 to 0.24 mm on
  a 0.25 mm wire) holds nothing.
- *A plate model that does not show an earlier cut (D) - a limit.* The
  part model is judged as drawn: for a die whose model is the whole
  plate, steel the model still shows where an earlier cut took it out is
  read as there. Taking the earlier cuts out of a die's part model too
  would change the die's own kerf law (its product) and was not taken in
  this slice. The wire line now says what was done: "judged with the
  earlier cuts of <names> taken out of the stock (the part model as
  drawn)".
- *The agie die-group test.* With A the case "three die works" (DieR2
  on DieR's opening) reaches the die-group rule again, and a new case
  with a third, different opening asserts the rule's own words too.
- *An earlier cut is no plate edge.* The slug law gets the earlier cuts
  that were taken out (their region and names, `WireJob::earlier`). A
  piece that stands on one is named by it: "the cut of A1 leaves no
  steel to the plate behind the tab ... Move the tab or put the parts
  farther apart", never "runs off the plate ... use a bigger plate".

**Delta (final review S3): each pass at its own offset.** What an earlier
wire cut takes out of the plate is read pass by pass, as the wire laws
read the cut itself: an open run's passes split at its travel moves, a
tabbed cut's by its ranges, the others by their returns to the
threading point. Each pass is swept by its own kerf offset (a skim's is
smaller than the rough's) and a rapid (no wire through it) cuts
nothing. Before, the whole path was swept with the widest offset, the
rapids included: a skim at X60.145 (k 0.145) read as burning to X59.980.

**Delta (final review B5): drilled holes are out of the plate.** Every
drilling before the wire cut (in its setup or an earlier one, not
suppressed) is taken out of the stock before the hold law: each hole
where the drill really plunged (its toolpath), at the drill's own
diameter, placed in the wire setup's frame, as a polygon round the
circle (never inside it). A blind hole is taken out at every height, on
the safe side: a tab that a blind hole weakens at one height is read as
weakened through. A drilling whose holes cannot be placed (no toolpath,
a tilted cut, the part on its side in either setup) leaves the tabs'
steel unknown: a tabbed cut is refused by name ("the tabs are not
judged: the holes of ... cannot be placed"); an untabbed one is judged
without them. The least link (`link_min`) and the plate are read on the
same steel, so a neck left between a hole and a kerf is held to the
wire's diameter like any other. Limits, said: bores, threads and milled
pockets are not taken out yet; a die whose part model is the whole
plate judges its own wall against the model as drawn (D above), so a
hole the model does not show is not in that wall.
- *Only drill cycles (a named limit).* The plate law takes out drilled
  holes and earlier wire cuts only. Steel that an earlier Bore, Thread,
  Circular or 2D Pocket/Contour (or any other machining) takes out is
  not judged; the wire line names those operations ("the steel that
  ... took out before is not judged - only drilled holes and earlier
  wire cuts are taken out of the plate"), so it never claims more.
