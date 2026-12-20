## #2658 - Whole-model 2D Contour: a new outline's ring starts where the stock stands

**Decided.** The whole-model 2D Contour gets the setup's stock as a closed
solid (`ContourParams::stock_solid`, type `machining2d::StockSolid`). In
`reach_up` (#2597), a ring of an outline that grows below Top Z no longer
takes every level above its first one. It starts at the first of those
levels where stock stands strictly above the level
(`slice::material_overhead` of the stock, grown by its mesh error + 0.01 mm)
inside the area its pass can touch, less the sweeps already cut (the
cover) and less the part (the band's centre region shrunk by the tool
radius, which the tool never enters). Over the level before it no stock
stands there, so the first bite is at most one stepdown: #2597's law,
read with the stock. With no stock over any upper level, the ring starts
at its own first level. The refusal by name of a ring that cannot be
proven clear stays, at the levels the ring still cuts.

- The area the pass can touch is the ring line's band of half width
  `r + reach`. `reach` sums the lead-in and lead-out (a linear or
  perpendicular lead its length, an arc or tangential lead twice its
  radius), both straight extensions, the entry (a helix its diameter, an
  arc entry twice the larger of its radius and the tool diameter) and one
  tool diameter for ramp chords. A sum of bounds: too large only keeps
  levels. Without it a lead could bite stock that the skipped levels' leads
  used to clear (pin: `stock_within_the_reach_of_a_lead_keeps_the_levels_over_it`).
- The app passes the stock only where its mesh error is proven
  (`contour_stock::allowance`, the plunge cover's own reading) and no
  carried stock enters the setup (the incoming block is the carry's, not
  this mesh). In a tilted frame the stock is taken into the plane's frame
  (`Frame::local_facets`), under a turned WCS it rides with the stock
  facets. Every other case gives `None`: #2597's law, unchanged.
- A level whose stock cannot be sectioned, or a touch area that cannot be
  drawn, keeps the levels from there down (#2597's law).

**Second change, same cause.** The new first plunge of such a ring is
convicted by law (d3) (`PlungeTooDeep`, #3679): that law caps an uncut
column at the stock's highest point. #1091 re-reads law (d)'s dives
against the stock and part solids for the same reason;
`verify::acquit_plunge_by_stock_top` now re-reads law (d3)'s feed plunges
the same way, on the same solids and gates (`stock_top_law::acquit`: a
proven stock chord, closed shells, the model excess). It only removes a
conviction whose bite, from the lesser of the move's start and the highest
facet within the tool radius (a ball's lifted rim not credited), is within
the conviction's own limit. Without it the fixed path carries a false
9 mm `PlungeTooDeep` where it bites 1 mm of the casting.

**Why.** The issue's proposal. Over a near-net casting the added passes of
#2597 cut air: in the pinned part (a 20 x 20 boss on a 60 x 60 base, a
casting 2 mm round it to Z 7) the base ring cut Z 12, 9, 6, 3, 0; it now
cuts Z 6, 3, 0. A box or cylinder stock stands to its top over its whole
footprint, so a ring whose reach meets it at all meets it at every upper
level: the path is the same, move for move
(`a_stock_over_the_whole_reach_keeps_the_path_move_for_move`).

**Dropped.**
- The stock at the start (the cuts of earlier operations, #6555): the raw
  stock holds it, so the raw stock is the conservative reading. #6555's
  level arms (PR #7065) can lower it later through the same field.
- A stock region (2D outline) per level from the app: the levels and the
  off-grid levels from a stock over Top Z are the kernel's, so the kernel
  sections the solid itself.
- Testing only the ring's own sweep, as the cover test does: it ignores
  the leads (above).
- A new argument on `contour_whole_bodies_with` and its twins instead of a
  field: the field reaches all three entry points (plain, finish, "Do not
  touch") and the finish's radial bands with no signature change; the cost
  is one `stock_solid: None` line in each `ContourParams` literal.

**Cost to change.** One field and one module (`contour_stock_start.rs`);
`None` restores #2597's law. The plunge re-read is one function in the sim
and one call in `stock_top_law::acquit`.
