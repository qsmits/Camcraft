## #7909 - The Heights key and the Drill page's tip Z are in the work offset of the height rows

**Decided.** The Heights key card and the Drill page's depth summary show
their Z values through the one conversion that the operation page's height
rows already use (`egui_app::heights_row::program_z`): the program Z in the
setup's work offset where those rows claim one, world Z where they do not
(a turned or flipped WCS, a part held in the spindle, work that is not a
mill's). A tilted operation keeps its distance along the tool axis.

- The key's title names the frame once, after the operation name:
  `HEIGHTS · <OP> · G54` (the setup's work offset name, as the rows'
  `= Z ... in G54`), `· WORLD Z` where the rows claim no work offset, and
  nothing more for a tilted operation, whose values say "along tool axis".
- The Drill page's "Deepest tip Z" and "Floor Z" are program Z, so the
  page's own hint ("the tip Z is the Z the posted drill cycle reaches") is
  true. Where the rows claim no work offset, the lines read "Deepest tip
  world Z" and "Floor world Z", and the hint says the rows' own no-claim
  text instead of the posted-Z sentence. A lathe drill is such a case (the
  rows claim no work offset for work that is not a mill's): its number is
  unchanged, its label now says world Z.
- The drill summary's frame cache keys on the conversion's value at Z 0
  (the program Z is world Z less the work zero's Z, so that value names the
  frame): a moved or a new work zero builds the lines again.

**Dropped.**
- A frame name on each key row ("-2.00 mm in G54"): four repeats of one
  word in a small card; the title names it once.
- A second conversion through `posting_program_z::program_z` (which also
  claims a WCS turned about Z): the brief of the issue is one conversion,
  the one the page rows use, so the key and the rows cannot disagree.
- Showing model Z beside program Z on the key: the issue allows it where it
  is useful; no surface asked for it.

**Cost to change later.** Low: display text and values in the ui crate. No
generated path and no posted program changes.
