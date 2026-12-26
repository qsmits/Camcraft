## #9200 - A V-Carve source must tell its outside

**Decided.** A V-Carve with a whole model as its source, or with the stock
over a part, is refused by name when a body that it reaches does not tell its
outside. The same holds for a pick on the stock that covers land of a part
(#9193). The test is `pick::winding::winding_of`: each body that is not
`Outward`, after the gaps of the mesh are closed (see "Gaps"). The refusal says
what is wrong with the body, and the way out.

**Why.** The rules of #9097 and #9170 find an engraving by the faces that look
up. When the facets of the floor are wound inwards, the floor looks down. It
was not found, and the carve cut the finished land round the letter. The
import turns a body that is wound inwards as a whole. It does not repair a
body with some facets the wrong way.

**Which bodies are read.**

- The stock over a part: each body with a facet over Bottom of Part Z. A body
  that is wholly under Bottom is not cut, so it is not judged. When Bottom
  does not resolve, each body is judged.
- The source itself, a whole model or a stock with the shape of a model: each
  body with a facet that goes under Top and over Bottom. A body wholly under
  Bottom, or wholly over Top, is not judged. The rule stands in
  `vcarve_stock::check`, because Bottom is known there. The region is built
  after it, so the words of the other rules are asked for first.
- A pick on the stock (#9193): when the picked area covers land of the part,
  each body with a facet over Bottom, as for the stock. When it covers no land
  (the edges of the engraving, the ground round raised letters), no body. The
  rules for such an area read the section, the flat floors and the slopes, and
  none of them reads which side of a facet is outside. So the edges of the
  engraving stay the way out that the refusal names.
- Each solid of a STEP file is read alone, as the section reads it (#917).
  Two solids that meet at one edge are two closed bodies. The floor of an
  engraving is in the same solid as its walls, so this does not hide it.

**The order.** The rule comes last. Where the flat floor, the closed hole or
the sloped face is found, those words stay: they say more.

**Gaps.** A mesh can have each facet wound the right way and still read as an
open shell: one corner is a little off, or two facets divide one edge in a
different way (a T-vertex). `main` carves such a mesh with the correct path. So
before a refusal the gaps are closed for the reading (`pick::winding::healed`):
corners weld, and an edge with no partner is split at the corners on it. This is
done at 0.1 um (the weld of the winding check and of the section), then at
0.005 mm (half of the least floor depth of #9097). The model of the user does
not change. An inward floor that is cut loose in this way then reads as wound
both ways, and it is refused.

**The limit of the gaps.** With a gap over 0.005 mm the shell stays open, and
it is refused, also where `main` carved the correct path. This is an accepted
limit (#9209): the refusal is visible, and a wider weld could hide a floor. The
way round is to repair the mesh. #9263 tracks a better way.

**A loose fragment in one plane** (a stray facet, a plate with no thickness)
beside a closed body has no outside. It is laid level, turned to look up, and
given to the rule of the flat floor. In the material it hides nothing, so it is
no fault. As the floor of a letter that goes through the part it is refused.
A mesh with no closed body keeps its refusal.

**A body under Bottom as the floor of a letter.** A letter can go through a
plate, over a base body that is wholly under Bottom. The base is not cut, but
its top is the floor of the engraving. So when a body that is not reached does
not tell its outside, all its faces are turned to look up and given to the
rules of the flat floor and of the closed hole. They find what they find under
a base that is wound the right way, also a sloped floor and a loose sheet. The
faces of the model are given with them, because a right body and a faulty one
can close one hole together. Under
a flat block there is no letter to go through, so a void or a damaged body
there carves as before. When the closed gaps show the outside, the other rules
read the body, and it is no fault here.

**Dropped.** To read a flat floor on its two sides: a letter with a hidden
flat face, and the bottom of a model, then look like a floor too, and an
engraving with no flat floor is still missed. A repair of the winding in the
operation: nothing here changes the geometry of the user, and a guess that is
wrong cuts a finished face.

**What is refused now and carved before.**

- A model of only the letters with a mesh fault that does not touch its
  section: facets wound both ways, or an open shell (a letter with no bottom
  face). An open shell can be wrong as a whole, and nothing shows it.
- A part with a closed void that goes over Bottom: the carve goes into the void.
  The shell of the void is wound inwards by right, so the refusal names the
  void and the way out (Bottom above it). This holds for each source. A void
  wholly under Bottom carves as before.

Two parts of a letter that meet only at one vertical edge, in a mesh with no
solids (an STL file), are no new refusal: the slicer refuses them already.

**Stamp.** The digest of a model does not read the winding, so an old path of
this kind stays Fresh. Each V-Carve without picks, and each one with a pick on
the stock, reads Stale one time (`stamp_9200`). A V-Carve with other picks
keeps its stamp.

**Not found.** A floor under Bottom that is not level and that closes only a
part of the letter. The rule of the closed hole does not find it with the right
winding either (#9097).

**Cost to change.** Small: one function, `vcarve_op::winding::tells_outside`.
