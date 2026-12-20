## #7515 - the verify's island-section index: a Y-bucket grid over the region's own edges

- **Decided.** `SliceIndex` (#3615) lists the region's own edges in Y buckets, about 4 edges to a bucket, instead of a
  Y-slab index that copied every edge, both Y bounds and `usize` slab lists. A bucket keeps its edges as runs:
  `(loop, point)` and a count of edges that follow each other in that loop. An edge that spans more than 4 buckets
  (`LONG_SPAN`) is kept once in a long list, sorted by `ylo`, with a second order by `yhi`; it is in no bucket. A query
  applies the source's half-open test and `x_at` to each edge of its bucket's runs, and to the long edges of the
  shorter of the two prefixes (`ylo <= q.y`, `yhi > q.y`). Every plane is still sliced and kept (PR #3620's rule).
- **Why.** The island cache kept one section and index for each distinct cut plane until the path's verify ended. On a
  textured relief the index was 89 percent of the cache (133 bytes for each edge), and the peak of a 3D Finish grew
  with about the fourth power of the width (16.6 GB at 90 x 90 mm). The grid keeps 6 to 8 bytes for each edge on a
  relief section; the region's points (16 bytes for each edge) stay.
- **Same verdicts.** The bucket of a Y never decreases as Y grows (correctly rounded subtraction and product, then
  floor and clamp), so a short edge is listed in the bucket of every Y of its span, once. A long edge whose span holds
  `q.y` is in both prefixes, so the shorter one holds it, once. Edges read that do not span the query fail the source's
  test. The XOR runs over the source's crossing set. Pinned bit for bit against `Region::contains` in
  `slice_index_tests.rs` and `slice_index_long_tests.rs`.
- **A section too large to number** (more than `u32::MAX` listed edges, loops or points) keeps no index, and each query
  reads `Region::contains` itself: exact, slower, and never a failed slice. PR #7539 refused such a section and read it
  as a failed slice, and its description said that this fails closed for every law. That was wrong: the column law
  (`island_holds`), `part_at` and the boundary samples read a failed slice as no island or no part (review of #7539).
  The reads of a slice that fails for a geometric reason are as on `main` and have their own issue.
- **Dropped.** The coarsening of #7539 (4 times fewer buckets while the slots passed 6 for each edge): a few long edges
  made the whole grid coarse. On a comb of 2,048 teeth on a rail it fell to 2 buckets, so a query in the rail's Y read
  all 4,098 edges. A bounded cache with recompute: a replay of the 60 mm access log needs 5.5 times (optimal eviction)
  to 11.6 times (LRU) as many slices, and slicing is already most of the verify time. Merged or skipped planes: they
  change the sections that the laws judge (#3615). Releasing a plane after law (c) reads it: law (d) reads 77 percent
  of the planes again later.
- **Measured** (release, our own regions, best of three rounds on six cores of a shared machine; "Y-slab" is the index before #7539,
  "#7539" the coarsened grid; answers compared with `Region::contains` at every query, no difference):

  | Case | Y-slab | #7539 | This |
  |---|---|---|---|
  | Relief section, 318 edges: one query | 24.9 ns | 61.2 ns | 34.9 ns |
  | Relief sections, 136 to 344 edges: one query | 24.9 to 41.4 ns | 61.2 to 70.5 ns | 34.9 to 40.0 ns |
  | Relief sections: bytes for each edge | 120 to 142 | 10.3 to 11.2 | 5.2 to 7.0 |
  | Comb of 2,048 teeth on a rail (4,098 edges): a query in the rail's Y | 8.5 ns | 6,385 ns | 49.9 ns |
  | The same comb: a query across the teeth (all 4,096 tooth edges cross) | 4,428 ns | 9,729 ns | 8,499 ns |
  | The same comb: bytes for each edge | 135.9 | 16.0 | 33.0 |
  | Comb of 65,536 teeth: build | 1.9 ms | 364 ms | 3.9 ms |
  | Comb of 65,536 teeth: a query in the rail's Y | 8.4 ns | 202,315 ns | 80.0 ns |
  | Comb of 65,536 teeth: a query across the teeth | 141,814 ns | 314,521 ns | 330,725 ns |
  | Comb of 65,536 teeth: bytes for each edge | 136.0 | 32.0 | 33.0 |

  Whole 3D Finish runs on the self-made reliefs of #7515 (`main` `3205ef4a6` with #7539 against this, release,
  `taskset -c 0-5`, one run at a time; peak is the VmHWM of the Finish's `generate`, CPU its user + system time; the
  machine ran other agents' builds, load average 34 to 50, so CPU differences under about 10 percent are noise):

  | Relief | `main` peak | This peak | `main` CPU | This CPU | Findings, posted program |
  |---|---|---|---|---|---|
  | 30 x 30 mm | 99 MB | 100 MB | 12.3 s | 10.2 s | identical |
  | 60 x 60 mm | 741 MB | 695 MB | 75.7 s | 72.1 s | identical |
  | 90 x 90 mm (two runs each) | 3,370 and 3,371 MB | 3,215 and 3,215 MB | 308.8 and 329.4 s | 326.8 and 344.9 s | identical |

  A query across a comb's teeth must read every tooth edge, as the source does; it stays within 1.1 times #7539 and
  about 2 times the Y-slab index, which kept each edge's points next to its bounds.
- **Bucket count.** Edges to a bucket against cost (the runs in place, measured on an earlier build of this branch with
  the same query; one relief section of 318 edges, ns for each query, bytes for each edge): 1: 62 ns, 26.5; 2: 30 ns, 13.4; 3: 33 ns, 8.8; **4: 36 ns, 7.3**; 6: 42 ns, 5.0;
  8: 44 ns, 4.2. Four keeps the bytes under those of #7539 and the time within about 1.4 times the Y-slab index's.
- **Not done here.** The peak still grows with planes x section size. A bound needs a cheaper slice first (#3593),
  then a bounded cache.
- **Cost to change later.** Low: one file and its tests; `IndexedSlice`'s API is as before #7539.
