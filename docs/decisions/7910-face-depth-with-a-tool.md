## #7910 - A new Face's depth per pass at the join of the UI flow and main

**What was decided:** (owner, 23 Dec; it replaces "one pass up to the
cutting length") a Face made with a known tool takes, per pass:
1. the stepdown that the tool states for the material, where it states one;
2. else at most 0.5 x D with an end mill (flat or bull-nose), and at most
   2 mm with a face mill, never deeper than the cutting length.

Face mills are the cutters with an indexable body (45 degree, square shoulder, high feed, round insert) and those that do not cut to their centre (shell mills, router surfacing bits); they, and every other cutter that can Face, take the smaller of the two numbers.

The skin comes off in equal steps no deeper than that. The number follows a
tool change and a material change while it still is what the tool gave; a
typed one stays, and a saved Face keeps its number. The page says where it
comes from ("= 0.5 x D"). A Face made without a tool keeps main's #7910
seed of 0.5 mm per pass (`FACING_STEPDOWN` in `operation/kinds.rs`, not
touched). Cut Z is the part top of #7910 everywhere.

**Why:** the whole cutting length in one pass is too deep for a cut at 75 %
of the diameter, and nothing warned of it (the chip-load check does not
read depth). Main's 0.5 mm steps are the default for a Face that knows no
tool. The trial's reader found that seven pins of main were red on the
difference between the two.

**Main's pins:** those that make a Face without a tool stay as they are.
The pins that make a Face with its tool (`seed_for_tool`) are refitted to
this rule, each by name:
- `tests/face_air.rs` `a_face_at_the_part_top_cuts_and_gets_no_air_note`:
  2 mm of skin under a 6 mm end mill is one pass at the part top.
- `tests/operations/face_default.rs`:
  `a_default_face_takes_the_layer_over_the_part_in_steps_and_leaves_the_part`,
  `a_layer_that_is_no_whole_number_of_steps_ends_on_the_part_top`,
  `a_default_face_over_common_stl_sizes_generates_to_the_part_top`,
  `a_tilted_default_face_steps_down_to_the_part_top_along_the_tool_axis`,
  `an_inch_document_gets_the_same_face_in_mm` and
  `mcp_add_operation_gives_the_same_default_and_a_stated_number_wins`.
  They read the rule's step in place of `FACING_STEPDOWN`. Each
  still checks main's promises: the layer comes off, no move goes under
  the part top, the last level is the part top, and no level bites deeper
  than the seeded step.

**Dropped:** 0.5 mm steps for every new Face (a 6 mm end mill would take
2 mm of skin in four passes), and the whole cutting length in one pass (a
10 mm end mill would face 22 mm deep).

**Cost to change later:** the rule is one function (`operation/face_step.rs`)
plus the pins named here and `stock_material_reseed.rs` `face_depth`.
