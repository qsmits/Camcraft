## #7247 - Haas VF-2 family states its slide strokes

**Decided.** `haas-vf2.mch`, `haas-vf2ss.mch` and `haas-vf2-hrt210.mch`
state `stroke` X 762, Y 406, Z 508 mm, equal to their `-L..L` travel, and
their descriptions name the Haas VF-2/VF-2SS/VF-2TR Machine Layout Drawing
(2023), page 4, as the source. The three files join `STATED` in
`crates/post/tests/post_engine/shipped_strokes.rs`, and
`crates/app/tests/haas_machines.rs` pins that a 1000 mm X span in one set-up
is refused on each of them and a 600 mm span is not.

**Why.** The #5817 pass left the Haas files without a stroke because no
source was named in the file. Haas publishes the travels in the layout
drawing, and the stated travels already agree with it, so the span check of
#5767 can judge these machines. The VF-2 + HRT210 file already cited the same
drawing for `nose_to_axis`.

The user guide no longer lists the files that state a stroke. It says when a
shipped file states one and where the machine editor shows it, so the text
stays true when a later file gets its strokes (#7336).

**Dropped.** Adding the three files to the list in the guide: each such
change would make the list old again. Citing the November 2021 drawing as
well: it gives the same values, and one named source is enough. Stating a stroke on the VF-2SS YT,
Mini Mill, DM-1, DT-1 or VF-7: no local source was checked for them (out of
scope of the issue).

**Cost to change.** One number per axis in each file; the two tests name the
expected values.
