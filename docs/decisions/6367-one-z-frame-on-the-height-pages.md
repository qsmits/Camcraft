## #6367, #7909 - One Z frame for the heights of an operation

**Decided.**

- #7909 put the Heights key and the compact height rows in the program Z of the setup's work offset. The tab pages of the other kinds still printed world Z in the echo beside the field, with no name. The echo, the retract note and the cone tip note now read `heights_row::z_text`: "Z +25.000" (program Z), or "world Z +57.000" where no work offset may be claimed. The echo names the work zero ("in G54") and stands on its own line under the field, as in the compact rows. Beside the field the row cut it to "(= Z +2...".
- The key and the rows print one form: a sign, three decimals.
- The key's title still names the work zero after the operation name.
- The clearance and retract cylinders of Rotary Flow and Rotary Guided are radii. Their echo says "(= R 45.000)" (before: "= Z 45.000"). No work zero moves a radius.
- Display only. The stored heights, the toolpath and the posted program do not change. `the_shown_z_is_the_posted_z_and_the_stored_heights_stay` pins it with a work zero at Z 22.

**Left open.** The number in the field of a "Fixed value" height is the stored world Z. It is an input, and to change its meaning would change saved jobs. The echo beside it gives the program Z.

**Cost to change.** One function, `z_text`.
