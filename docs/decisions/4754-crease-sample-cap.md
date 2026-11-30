## #4754 - Crease pair: prove each kept chord, not only its samples

**What was decided.** `shrink` (`crates/motion/src/finishing3d/crease.rs`)
keeps a chord between two samples only when both samples rest and the whole
chord is clear of every facet. The check is the exact segment-to-triangle
distance, with the same bite allowance as the point test `rests`
(`1e-6 * max(r, 1)`). A stretch is now a run of proved chords. The sample
count stays `clamp(4, 32)`.

The exact distance (`seg_tri`, with `pt_seg2` and `seg_seg`) moved unchanged
from `multiaxis/rotary_flow_guard.rs` to the new
`finishing3d/seg_dist.rs`. The Rotary Flow guard imports it from there.

**Why.** A sample spacing cannot close the defect class. A facet smaller
than any spacing can stand inside the sweep between two resting samples.
The exact chord distance has no such limit: a kept span is clear along its
whole length. Corner and Pencil share `shrink`, so one change covers both.

**Considered and dropped.**

- Remove the cap of 32 and sample at a spacing from the radius and the
  tolerance (the first option of the issue). Dropped: a finer spacing still
  misses a smaller facet, and each sample scans all facets. It also moves
  each mid-edge clip point of a span longer than `8 r`, so recorded programs
  change with no safety gain. The cap now limits only the clip resolution.
- A second copy of the segment-to-triangle distance in `finishing3d`.
  Dropped: two copies of one safety law can drift. `multiaxis` already
  imports `closest_pt_tri` from `finishing3d`, so the move adds no new
  direction between the two modules.
- Use the tolerance, not the bite allowance, as the chord limit. Dropped:
  the samples and the chords must agree, or a chord that touches a sample
  point gets two answers.
- Keep both stretches when an obstacle splits a span. Dropped: `shrink`
  returned one stretch before this change (the longest), and its caller
  takes one. The other stretch stays uncut. That is rest material, not a
  gouge. A change there is new behaviour for a different issue.

**Cost to change later.** Low. `chord_clear` is one private function with
one caller. The pins are in
`crates/motion/tests/finishing3d/crease_chord.rs`.
