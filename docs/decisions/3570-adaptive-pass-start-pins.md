## #3570 - 2D Adaptive pass start: the owed pins of PR #3402

**Decided.** Tests only; no toolpath changes.

1. The fig8 Outside rings fallback gets the full-width meter of
   `offset_pass_start` (`flanks.rs`, shared by `#[path]`), pinned at 0
   points (`rings_engagement::fig8_outside_adaptive_rings_fallback_cuts_no_move_at_full_width`).
   It is on the heavy lane: one generation (about 49 s in debug) and the
   meter (about 20 s) are over the 60 s debug budget.
2. The strict assert of the first #3355 pin is back in
   `fig8_inside_adaptive_starts_on_the_part_wall_and_cuts_out_to_the_edge`:
   the last planar feed ends in air past the stock edge. It holds on main
   again: the #3744 ring set walks the band as one set, and the outer edge
   is its last piece.
3. The count: #3622/#3754 already made one area count one time
   (`area_notes`, pinned in motion by
   `an_adaptive_ring_fallback_with_a_guard_fallback_counts_one_area`). The
   fig8 Inside and Outside pins now also assert `areas: 1` on the
   operation's warning, so the app-level count is pinned too.
4. Auto reads neither the stock nor the side: a motion pin
   (`auto_reads_neither_the_stock_nor_the_side`) compares the Auto plan
   under each stock and `around_part` with the plan of `pocket_started`
   (the Auto path before #3355), byte for byte. The existing pin covered
   the stock alone.

**Why.** Each item asks for proof, not a change. The readings on main
(cb01e1b02) already meet each item, so the pins hold them.

**Dropped.** An app-level Auto pin that changes the stock and compares the
fig8 output: with Outside containment the area itself depends on the
stock, and open PR #7065 makes the 2D level arms read the stock at the
start, so such a pin would clash with it. The motion pin sits below that
arm. A pin of the Inside full-width cuts was dropped: the Inside walk cuts
its first ring along the part wall by design, said by its note.

**Cost to change.** Low: test files only. A later change that makes the
fallback rings take the full width, ends the Inside walk inward, counts one
area twice, or lets Auto read the side turns a pin red.
