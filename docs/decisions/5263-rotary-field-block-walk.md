## #5263 - Rotary stock field: judge blocks inside a brick, search an entry only where it can lower

**Decided.** The field's per-brick cut walk (`stock_sim::field_brick`, split
from `field_batch` by the 400-line law) keeps every law it had and does less
work in three places, each writing the same bits as before:

1. A mixed brick is judged again as eight 4-cell cubes, and a mixed 4-cube
   as eight 2-cubes, by the brick test's own bound (Clear past `cap` + the
   half-diagonal + the residual slack, Deep that far inside) before the
   per-cell law runs.
2. The ray-entry search (`field_ray::vertical_entry`, up to ~75 distance
   calls) is skipped where the cell's stored entry is 0, or is already at or
   below `phi - residual - 1e-9·cell`. Every entry the search can report is
   a point the solid provably covers, so it is at least that far up the ray,
   and the layer keeps the lowest entry.
3. One sweep's visit reads the brick's cut and entry values from a copy taken
   when the visit starts (each cell is read once, before its one write), and
   calls `claim_record` / `up_record` only for a value that changes. Both
   still read again before writing.

**Why.** Profile of `the_contour_kind_reads_the_radial_law` (release, Linux):
58% `Sweep::dist`, about half of it inside the entry search; 15% the walk and
its SipHash lookups. Each rotary sub-chord sweeps the shanked ball, whose
shank spans the field, so a brick its skin runs through was walked whole.

**Measured** (release, Linux x86_64, `CARGO_INCREMENTAL=0`, one host, before =
`main` 037ac66ebe, each run alone): the Contour case's `simulate_rotary`
(`the_contour_kind_reads_the_radial_law`, 92,813 sub-chords) 184.2 s -> 74.6 s,
2.47x; that test whole 220.8 s -> 111.4 s. Offset 94.8 s -> 36.4 s (2.60x), Flow
74.1 s -> 33.4 s (2.22x), Parallel 18.1 s -> 7.6 s (2.39x). All 11 `--ignored`
cases of `rotary_field_parity` at 4 test threads: 221.1 s -> 115.9 s, every
height and sign reading the same. The workload still exceeds 60 s (Contour alone
is 74.6 s), so #3429 stays open.

**Dropped.**
- Coarser stock cells, a looser verdict tolerance or fewer sub-chords: each
  changes results. The issue keeps all of them.
- Preparing the shanked parallelogram's constants once per sweep (same
  floats): measured 2.5%, not worth a new module and a changed enum variant.
- A faster brick hasher: changes map types across the field modules for a
  few percent.

**Pinned.** `field_brick_tests` runs a turning groove and every upright and
posed tool solid through the block walk and through the reference walk
(origin/main's per-cell walk, test only), and asserts every cut, entry, full
count, dirty brick and the bounded flag bit for bit, and again on cuts that
run past the cut region (a claim in a span's last row, where that row starts an
octant). `every_reported_entry_lies_at_least_phi_minus_residual_up_the_ray`
pins the entry bound's premise on every search the reference ran, and
`the_entry_bound_skips_only_an_entry_the_layer_keeps` pins the bound itself.
`stock_field::
field_rotary_cost` pins the cost: 17,845 cells evaluated per sweep before,
9,798 after, bound 12,000.

**Cost to change later.** Local to `field_brick.rs`. Dropping the block
levels or the entry bound restores the old cost and changes no result.
