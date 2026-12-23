## #8152 - a staged Face reads the stock under its tool's swept disc, and a Face of the stock reads what the rough left

**Decided.**

1. `top_stock::face_top::settle` reads the stock that earlier operations left
   under the disc of the tool radius swept along every move of the final path
   that can cut (each move that is not a rapid, and each rapid that goes down;
   arcs flattened to 5 um chords, the radius grown by the same 5 um). Before,
   it read over the box of those moves grown by a tool radius plus the larger
   of a radius and half a stepover, joined with the box of the facer's region
   grown by two tool diameters. The first try now reads over the facer's own
   region (turned back), not that grown box: the loop reads the path itself
   and stages again when the stock under it stands higher, as before.
2. A Face whose source is the stock (no stock declared beside it) reads the
   remaining stock from the stock facets that it already has
   (`LevelStock::remaining_faced`), so a finish Face of the stock stages from
   what a rough Face of the stock left. Before, it kept the raw stock top
   (item 7 of `6549-face-stepdown-feed-height.md`). A Pocket of the stock is
   not changed. The read stays lazy (#6555, pinned by
   `stock_chain_status_and_raw_top_face_do_not_sweep`): it simulates the
   program ahead only when the Face has a Top Z and the raw top stands
   over it, the one case where the raw top can refuse the first bite.
3. Every Face writes the scoped stamp salt `face-swept-disc-stock-8152`
   (`operation/stamp_8152.rs`, the #3704 law). The levels change, so a Face
   cache that a project saved under the old read reads Stale one time, and the
   post refuses it until the operation is generated again. The salt is on each
   Face, not only on a Face with a stepdown: the rapid stop of a Face without
   one reads the same stock top. No other kind changes its stamp, so
   `GENERATOR_OUTPUT_VERSION` stays the same.

**Why.** The boxes read raw stock that the tool never reaches: a finish Face
whose rough left raw stock a few millimetres beside its path was refused with
"Face stock above Top Z exceeds the first stepdown", and so was each finish
Face of the stock. The swept disc covers each place the tool meets (it is
inside the old boxes, and the grid read still pads it by one cell diagonal),
so the read is never lower than the stock under the tool. The radius is what
makes the read safe:
`a_finish_face_whose_flank_alone_meets_raw_stock_stages_from_the_raw_top` pins
it with a finish whose tool centre never crosses the raw stock.

**Not fixed here (the issue stays open).** The issue's first case, a finish
Face of a 90 x 50 mm part on 101.6 x 63.5 mm stock, is still refused. The rows
of the rough and of the finish end with the tool's edge on the part edge, and
the rough leaves the raw stock as a wall that starts there. The stock grid
read (`stock_sim::region_top`) counts each column within one cell diagonal of
the region, so it reads that wall, which the finish tool only touches. A grid
read cannot tell a wall at the disc's edge from a wall just inside it. To fix
this case, a read must know from the prior cuts' own swept regions
(`rest::prior_cuts`) that the finish's sweep lies inside the rough's sweep. That is
a new exact read under the safety floor, and it is not in this PR.

**Dropped.** Shrinking the read region by the grid padding: it reads less
than the stock under the tool where raw stock does stand within a cell of
the tool's edge, so the first bite could be deeper than one stepdown there.

**Cost to change later.** Small: the read is in `face_top.rs` and the one
call in `generate.rs`; an exact read from prior sweeps can replace `read`
there. The swept outline has an arc at each row end, so this read costs more
than the box read on a large plate: the review of PR #8162 measured 1.42 s
against 0.19 s for one rough and one finish (stock 600 x 400 mm, 10 mm tool,
`stepover` 1, test build). This is accepted for now.
