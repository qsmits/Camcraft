## #9019 - Rings bore: a rapid that ends in stock starts above that stock

Date: 2026-12-25

**Decided:** A rings bore keeps its plain plan, move for move, unless a rapid down of that plan ends in stock. Then only the holes with such a rapid are planned again: the first rapid stops the plunge height above the stock over that hole, never above the clearance plane, and the tool feeds down to the mouth. This is the pattern of the 2D Pocket and Contour (`LevelStock::carry_need`, #1559), read for each hole.

- The stock over a hole is the highest declared stock in the disc that the tool sweeps, lowered by the program ahead where the stock is analytic.
- The test for "ends in stock" is `top_stock::dives_into`, under the disc of the tool at the entry.
- The plane goes to the kernel as its own input for each hole (`machining2d::bore_carried`). It is not `stock_top`: that value is the input of the level law and moves no upright rapid (#4131). The cut levels do not move.
- A helical bore keeps its plan. It starts above the top of the whole stock already.
- Where the kernel refuses the raised plan, the plain plan stays with a `Carried stock:` note that gives the reason, and the rapid law blocks the post by name.
- A scoped salt (`stamp_9019`) makes each saved rings bore read Stale once. The stamp of the Bore in the example `2d/hole-work` is renewed (#9186); its program is the same.

**Why:** The first descent of a rings bore makes a rapid move to the mouth plus the plunge height. With the mouth at Z20, stock to Z25 and the default 2 mm, it stops at Z22, 3 mm inside the stock. The first version of this change wrote the stock over the holes to `stock_top`. That one value also sets the start of the helix, the cut levels and the entry of each other hole. So a helical bore beside a boss was blocked, and a bore in a hole that an operation ahead had cleared was refused for a cutter that is not centre-cutting. The two jobs post on `main`.

**Considered and dropped:**
- Write the stock over the holes to `stock_top`. Dropped: see "Why".
- One plane for all holes of the operation. Dropped: a cleared hole beside an uncut one then feeds through air, or is refused.
- Raise each hole that has stock in its swept disc, with no test of the rapid. Dropped: the read of the program ahead is wider than the disc by one cell, so the wall of a cleared hole reads as stock.
- Refuse the operation where the raised plan is refused. Dropped: `main` gives a path that the rapid law blocks, and the user can face the stock first.
- A change in a tilted (3+2) setup. Dropped: no carried-stock read of the 2D ladders works in a tilted frame. A rapid into stock is named there as before.

**Cost to change later:** `crates/app/src/operation/top_stock/bore_carry.rs`, `bore_carried` in `crates/motion/src/machining2d/bore.rs`, `stamp_9019.rs`. Pins: `crates/app/tests/bore_stock_over.rs`, `crates/app/tests/stepped_stock_rapid.rs`, `crates/app/tests/ladder_entry_height.rs`, `crates/motion/tests/holes/bore_rings_stock.rs`.

## Reference

- Issue #9019: a 20 mm hole, Rings, a 10 mm end mill, mouth Z20, stock to Z25.
- The plunge height over the top of the cut is the approach that the kernel has already (public RS-274 R-plane practice). No vendor material was consulted.
