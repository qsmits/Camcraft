## #8305 - Work zero and cutting heights on the piece held in the next setup

The raw-stock review (ranks 1–6 and 8) extends the vise rule to work zero,
the DXF V-carve guard and the start of a hole pattern.

**Use the piece that the earlier setups leave.** Read it through
`held_stock` in the receiving setup. A turned blank alone cannot tell us
that a face or a rim has been cut away. Keep the existing numbers for a
setup's own stock and for stock that no operation has cut. Leave BLK FORM
alone. It describes the original blank.

**Check whether there is steel to touch.** A box round the piece can have
corners in air. Keep such a point available as a calculated datum and say
where to touch instead. When the incoming stock is unknown, ask for the
earlier setup to be generated. A guessed corner could shift every move.
A point on the part or typed coordinates remain useful.

**Keep the stored zero where it is.** Save how it was placed and a
signature of the incoming stock for later review. Show a Review row when
a stock datum needs checking. A calculated offset can be intentional, so
moving it automatically or blocking the post would be wrong. Leave zeros
entered by hand or picked on the part out of this check. Older files lack
this distinction. A zero on a removed boundary of the raw block can then
raise a review even if the machinist typed it. Choosing a point again
records its source.

**Use the same heights for new work.** A hole and its spot start at the
remaining top unless the machinist gives a height. The V-carve guard needs
a known bottom. Invalidate older cached carves affected by the new guard
so a saved path cannot skip it. Keep the other verification checks in force.

**Cost to change later.** A change to what counts as contact belongs in
the shared reader and its geometry tests. Changing the meaning of a saved
datum also requires a project compatibility decision and undo tests. A
change to the V-carve guard requires checking which saved paths need to
be generated again.
