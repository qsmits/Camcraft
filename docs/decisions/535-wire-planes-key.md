## #535 - The Planes key of a wire cut (flow slice 52c)

**What was decided.**
1. For an operation of the wire family the heights key card is the Planes
   key: title "PLANES · G54" (the frame the height rows claim), rows Upper
   guide (only when the machine file states `edm.upper_guide_z`), Part
   top, Part bottom, each as a Z in that frame.
2. The upper guide is placed as the post and the wire verify place it:
   its machine Z moved by the work offset's Z. Its sample is a neutral
   grey: a part of the machine, not a plane of the cut.
3. The rows read the same draft planes as before (`interact::height_planes`
   is untouched); the card's name for a screen reader stays "Heights key".

**Why.** Frame 24 of flow v2 and the plan of slice 52 (Q4: no Heights on a
wire cut; top and bottom are reference planes).

**Considered and dropped.** The lower guide as a row: the frame shows the
upper guide only, and the lower guide stands under the table. Drawing the
guide as a plane in the view: that is interact.rs, which this slice does
not touch.

**Cost to change later.** Low: `planes_key.rs` holds the rows and the
title.
