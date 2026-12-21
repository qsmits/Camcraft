## #7520 - Swarf takes a flat end mill; no tool-type refusal added

**Decided (recommended option taken unattended).**

1. Swarf and Advanced Swarf accept a flat end mill and a bull nose, beside
   the ball (`tool_law::SWARF`). The table door and the generator door that
   said "needs a ball-nose tool" are gone for these two kinds. No new
   refusal by tool type is added. A cone or form mill is not offered: that
   is #3376.
2. The other ten multi-axis kinds keep their ball door for now. Their
   generators plan a sphere's support scan; the follow-up issue lists each
   one with the file and line of its ball assumption. This is the stricter
   reading of the maintainer's "no real need for tool limits", taken on the
   coordinator's order: a wrong tip height is a silent gouge.
3. Safety stays in the checks, and they now read the real shape. Law (f) of
   the verifier swept a flat or bull-nose cutter only on an upright, straight
   cut. A leaning pose read "not judged". It now sweeps the real cutter atoms
   through the leaning poses (`verify::posed_gouge`), so the rim and the
   corner of a tilted flat tool are seen. A pose it cannot judge (an arc, a
   non-finite move, more than 4096 intervals) gives `EnvelopeUnjudged`, which
   holds the post, with its named reason. This is the "incomplete" state of
   the Prime Directive: the project has no separate `Incomplete` status, and
   a held post with a named reason is its existing form. No new status was
   added.
4. The rotary kinds' radial law measures a ball. For a flat or bull-nose
   cutter it now says `EnvelopeUnjudged` and holds the post. Before, it would
   have read the flat tool as a ball: a silent pass.
5. The tip stays the pivot law's `c - r*a` (`retip::tip_of`). For a flat tool
   this stands the end face at the ball's foot: the cylinder holds the
   sphere, and the verifier judges the real body, so a face that is too low
   reads as a gouge, not as a pass.

**Dropped.**

- Opening all twelve multi-axis kinds at once: their generator math is not
  shown right for a flat tool.
- A new `Incomplete` result status: it touches the UI, the post and the
  project file; a held post with a named reason already does the job.
- A new refusal "unsafe tool" by tool type: the maintainer asked for none.
- Measuring the rest (uncut material) of a leaning flat path. It stays
  `RestUnjudged`, which holds the post. A flat swarf therefore generates and
  is checked for gouge and collision, but the post is held until the rest
  law reads a posed path. This is the strict reading; the follow-up issue
  asks for the measure.

**Cost to change later.** Opening another kind: add its generator proof, move
it to the `SWARF`-style set, and drop its door. Letting the post pass for a
flat swarf: teach `shaped_rest` a posed path.
