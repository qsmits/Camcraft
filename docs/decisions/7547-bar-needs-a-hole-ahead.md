## #7547 - A boring bar on a hole cycle needs a hole ahead, and its credit is its own disc

**What was decided**

1. A tool of kind Bore in a Drill operation is refused by name when the
   centre of a hole that it enters is not air down to the lowest point of
   the bar. The law reads the raw stock first, then the stock that the
   program ahead leaves. This is the reading of the tap law (#5180) and
   of the pilot law (#4990). A setup with no stock is never air.
2. The law reads the axis of the hole only: the stock facets over a
   0.05 mm disc, and the grid columns at the axis.
3. On a hole cycle, the rest grid cuts the bar as its own disc on its own
   path, with the nose radius as the corner fillet at the wall. The
   reading of the bar as a ball of its nose radius stays for the turning
   family only, where the moves carry the nose centre. Main #7651
   (#7452) made this rule first, in `rest/credit.rs` (`credit::of`: a
   Bore tool in an operation that is not a turning operation gets a disc
   with its nose as the corner). At the merge of main this PR dropped its
   own copy in `rest/ahead.rs` (`axial_bar`, `bar_fillet`) and keeps the
   rule of main: it covers the Drill and the Bore operation, the copy of
   this PR covered the Drill operation only. The parity rig keeps the
   test of main (a Bore tool on a Facing operation), and its rig
   (`stock_state/tests.rs`) is the one of main: this PR no longer edits it.
   Three pins of main in `rest/bore_nose_tests.rs` ran the bar below a D6
   pilot that stopped above the bar's bottom, and the pin
   `setup_sheet::predrilled` (#7705/#7659) ran the bar into solid stock.
   Item 1 refuses those programs. Their fixtures now drill a D1 pilot as
   deep as the bar first (`program_with`; in `predrilled` the operation
   "A" before the bar, read at the second hole). The pins of the floor
   read the floor of the bar outside r 0.5 (the lower bound inside the
   pilot at r 0.6, the floor check at r 1 instead of the axis). The pin
   `drills_ahead_is_never_below_the_nose_arc` reads the bar's own entry,
   which the pilot does not change. Dropped: a shallow pilot under a
   refusal exception for the tests (a test-only path), and a removal of
   the checks (it drops the #7452 cover).
4. The law credits a drill ahead that reached the bar's lowest point at
   the hole's centre (`drills`, as the pilot law reads it, #7454). The
   prior grid reads the columns about the axis on the drill's cone, above
   that point (z 12.106 over a tip at z 12 in a 40 mm stock; a 400 mm
   stock reads in coarser cells); the drill opens it all the same. The
   pin `a_drill_as_deep_as_the_bar_opens_its_axis_in_each_stock_size`
   holds it in a 40 mm and a 400 mm stock: a drill to the bar's depth
   posts, a drill 0.001 mm short is refused.
5. The reader `drills_ahead` keeps the 118 degree point for a tool that
   states no point. It is not changed.

**Why**

- A boring bar has no edge on the axis. Before this change the grid gave
  a bar with a nose a ball of the nose radius on the axis, one nose
  radius below the lowest point of the bar. It gave a bar with nose 0 a
  flat disc to the axis. A bar into solid stock generated, and a later
  operation read a hole that no tool cut.
- With the law, the centre is air before the bar runs. Thus the disc of
  the bar adds no credit on the axis. The grid keeps the lower of the two
  tools in each column: the cone of the drill and the floor of the bar.
- The pre-drilled entry of a pocket (`proved_holes`) reads its depth from
  the same grid and only raises it by the cone. A true grid makes that
  credit true. The 118 degree point of `drills_ahead` gives less credit,
  never more.

**Considered and dropped**

- No credit for the bar (as a probe). A tap or a thread mill after a
  bore to size would then be refused: the ring that the bar cut would
  stand in the grid.
- A wider circle for the law (a part of the bar's radius, or its nose).
  A Bore tool states no smallest bore and no edge length, so each such
  number is a guess, and it refuses a legal program (a drill of 8 mm
  before a bar of 10 mm).
- The field `center_cutting`. The catalog bar states none, and the
  default of the project file is `true`. A Bore tool is read as not
  centre-cutting by its kind.
- A check of each Bore cycle with a tool of a different kind (an end mill
  on a G85 cycle). The issue is about the bar. `refuse_solid_cycle` keeps
  its reading of those cycles.

**What it would cost to change later**

- A new field of the Bore tool (the smallest bore, or the edge length)
  can replace the constant `BAR_CENTRE` of `operation/bore_ahead.rs` and the
  disc credit of `rest/credit.rs`. The pins of
  `drill_prior/bar_on_solid_7547.rs` hold the law and the credit.
- The digest of the program ahead changes for an operation that follows
  a bar with a nose on a hole cycle: the atom of the bar is a different
  one. Such an operation reads Stale one time, and it generates again.
- Three existing tests bored a hole of the model in a solid stock or
  with no stock (`fine_bore_cycle`, `drill_reach_fit`, `drill_rplane`).
  They now take the stock from the model, or they pin the refusal.
