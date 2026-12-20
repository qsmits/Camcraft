## #7666 - the envelope rest scan reads the segments near each column through a bucket index

- **Decided.** `ridge_rest` (`stock_sim/ridge_scan.rs`) reads the centre path through `SegIndex`
  (`stock_sim/ridge_index.rs`): a uniform XY bucket grid over the segments' boxes, each box grown by the widest box
  test that reads it (`walk`'s band, `flank`'s reach), buckets about that wide. `walk` and `flank` read the list of
  the column's bucket, in ascending segment index, and keep their own box tests. Step 1 of the issue only.
- **Why.** Each lattice column looped over every path segment twice (`walk`, `flank`), so the scan cost columns x
  segments box tests, most of them on columns far from the path.
- **Same verdicts.** A segment is listed once in each bucket that its grown box touches, in ascending index. A column
  that passes a box test grown by `g` stands inside the box grown by `pad >= g` as computed (rounding is monotone),
  and the bucket of a coordinate never decreases as it grows, so the column's bucket holds every segment that the
  full loop accepted, in the same order. The readers compute the same values: `RidgeRead` is the same, bit for bit.
  Where that argument does not hold (a grow or a box that is not finite, a column point that is not finite, more
  segments than `u32`), the reader gets every segment, as before. Pinned against the full loop in
  `ridge_scan_tests.rs`.
- **Bucket size.** About the largest grow (the flank reach, `2r` for the shipped tolerances), at most 512 buckets an
  axis, and at most 32 slots for each segment plus 2^20 before the grid is made 4 times coarser. The size moves only
  time and memory, never the answer.
- **Dropped.** Skipping a column whose bucket is empty: it gives the same answer (an empty list reads as no contact
  and no flank), but it saves only a normal and two empty loops, so the scan keeps one code path. Indexing in
  `scan.rs`: #7269 edits that file.
- **Not done here.** Steps 2 to 5 of the issue (the raster, the rings and the verify's island sections).
- **Cost to change later.** Low: one new file and its tests; `walk` and `flank` read `path.index.near(q)` in place
  of the whole slice.
