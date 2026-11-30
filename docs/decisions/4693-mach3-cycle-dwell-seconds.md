## #4693 - Mach3 canned-cycle dwell P is always seconds

**Decided:** `mach3.cps` writes the dwell `P` of G82, G86 and G89 in
seconds always. The `dwellInMilliseconds` option stays declared. It no
longer changes any word, and its description says "No effect".

**Why:** The public Mach3 manuals say that the "G04 Dwell param in ms"
setting changes G04 only. A canned-cycle `P` is in seconds (Using
Mach3Mill, G82 and G89). The post writes no G04. With the option on, a
1.5 s dwell posted as `P1500`, and Mach3 reads that as 1500 s at the hole
bottom with the spindle on.

**Dropped:**
- Remove the option. A saved document or a script that sets
  `dwellInMilliseconds` would then fail the declared-option check by name.
  An option with no effect is safer than a broken post of an old project.
- Write a G04 block with the option's unit. The post has no dwell outside
  a cycle, so no G04 is necessary now.

**Cost to change later:** If the post writes a G04 later, that writer
reads the option. Removing the option later is a one-line change, with a
note for documents that set it.

**Follow-up:** #3530 item 3 asks to pin `P500` for a 0.5 s dwell with
this option. That item must pin `P0.5` now.
