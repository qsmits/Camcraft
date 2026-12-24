## #8695 - Ink pairs that were too near each other after the selection and rapid colours

**Decided.** Every pair of the table of the review is in the gate (`must_distinguish`,
`must_distinguish_on_ground`, `every_pair_of_the_ink_table_clears_the_floor`) and holds the
floor of 20 (CIEDE2000, as the eye of the mode sees it), or differs by form.

- **Kept:** the selection blues (`sel_face`, `sel_edge`) and the rapid ink (near-white on the dark
  ground, near-black on the light ground, grey for protan and deutan on the light ground).
- **Moved (colour-vision sets and the faded rapid):** the open boundary, the include boundary
  and the direction arrow of protan/deutan and tritan on both grounds, and the faded rapid of
  the operations that are not selected (`rapid_others`) on both grounds. The values are in
  `theme/verdict.rs`; the numbers of the pairs are in the pull request.
  The faded rapid is a dim mauve on the dark ground and a dark olive on the light ground, in
  every mode: the faded blue was 14 from a selected part, and the light-ground blue of protan and
  deutan was 5 to 8 from the selection.
- **By form, not by ink: the rapid against the part's own edges and wire.** No ink keeps a
  near-white or near-black rapid 20 units from the grey wire (13.5 on the dark ground, 12 to
  14 on the light ground) or from the shaded edge (7.4 on the light ground, 1.7 for tritan). The
  rapid is a dashed line, all of it: a dash is 4 chevron arms and a gap 3, at most 64 dashes on a
  move (`path_lines::push_rapid`, the one place that makes a dash); the key card's sample is
  dashed too. The rapids of the other operations are dashed the same way. *Dropped:* to change
  the wire and the edge inks (they are the part's own look and every mode shares them); a dash
  in the wide-line shader (a new pipeline for one line kind); a halo.
- **Limit:** the refusal ghost of a refused post draws its own lines and stays solid.

**Three small points of the review:** the comments of `theme/verdict.rs` no longer speak of a
blue rapid; the stock comment in `colorvision.rs` says 0.70 for selected stock;
`the_selection_contrast_table` asserts the floors it prints (the plain stock tint and the
selected face against the not-judged grey are named exceptions).

**Cost to change later:** the inks are rows of one table; the dash is three constants.
