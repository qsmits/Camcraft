## #7647 - Doosan DNM: the G43 H block carries its clearance Z word

**What was decided.** The Doosan DNM post (`assets/posts/doosan-dnm.cps`)
turns the length offset on as `G00 G43 H<n> Z<clearance>` in one block, as
`fanuc.cps` does since #6320. The height is the section's ClearancePlane,
else its RetractPlane. A tool change with neither plane is refused by name
("tool change with no clearance height stated ... G43 H<n> ... without a Z
word"); no bare `G43 H<n>` is written. The first X/Y traverse does not state
that height a second time, unless a block that moves came between (a motion
code, G28, G53, G91, a canned cycle, a probe move, a G65 macro call, or a Z
word), a G43.4 arm made a new frame, or the section ended. The code is the
#6320 code (`lengthOffsetOn`, `spendG43`, `g43Z`), copied: a `.cps` has no
include.

**Why.** The DNM runs a FANUC 0i-MF / 31i-B control. G43 adds the H value
to the end point of its own block; with no axis word, a control with
parameter 5006 bit 6 (TOS) = 0 moves Z by the offset itself, at the tool
change X/Y, a move the program never states (B-63614EN 14.1.1; B-64604EN-2,
6.1 and 6.2). The owner sample of a DNM 5700
(`docs/evidence/614-dnm5700-sample.nc`) writes Z in the G43 block.

**Choices taken unattended.**
- A touch probe's `M5` comes right after `T M6`, before the G43 block, as
  Fanuc does since the #6510 review: the G43 block now moves Z, and no axis
  moves before the probe's spindle stop. A same-tool section keeps its M5
  where it was.
- `G65` is in the list of blocks that spend the G43 height (Fanuc's list has
  no G65; the Doosan post writes Renishaw `G65 P9832/P9833` macro calls,
  whose motion the post does not see). The cost is at most one repeated `G00 Z` block; the gain is
  that no traverse trusts a height a macro may have left.
- The section's end also drops the height (Fanuc did this in #6320 and later
  relied on `spendG43` alone). A next section without a tool change states
  its own height.

**Dropped.** A shared prelude helper for the G43 block (it would change
`fanuc.cps` and the other posts too; the issue keeps the fix to Doosan). The
bare `G43 H` in the Mazak, Mach3, Mach4, Centroid and Haas posts is out of
scope ("Not checked" in the issue).

**Not confirmed.** No run on a DNM control; the TOS default of the DN
Solutions manual was not read. The `G43.4 H<n>` arm after the G43 block has
no Z word either (both posts, unchanged here).

**Cost to change later.** One function in the post and its pins
(`crates/post/tests/script_dialects/doosan_g43_z_word.rs`).
