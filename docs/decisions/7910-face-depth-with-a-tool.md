## #7910 - A new Face's depth per pass at the join of the UI flow and main

**What was decided:** a Face made with a known tool follows the owner's
approved Face rule (UI flow, F): one pass up to the tool's cutting length,
else equal steps no deeper than it; a stepdown stated in the tool's
cutting-data row wins. A Face made without a tool keeps main's #7910 seed
of 0.5 mm per pass (`FACING_STEPDOWN` in `operation/kinds.rs`, not
touched). Cut Z is the part top of #7910 everywhere.

**Why:** the owner approved rule F for the UI flow. Main's 0.5 mm steps
were the maintainer's #7910 default for a Face that knows no tool. Both
hold where each applies: a known tool can state its depth, and without a
tool there is none to state. The trial's reader found that seven pins of
main were red on this one difference.

**Main's pins:** those that make a Face without a tool stay as they are.
The pins that make a Face with its tool (`seed_for_tool`) are refitted to
rule F, each by name:
- `tests/face_air.rs` `a_face_at_the_part_top_cuts_and_gets_no_air_note`:
  2 mm of skin under a 6 mm end mill is one pass at the part top.
- `tests/operations/face_default.rs`:
  `a_default_face_takes_the_layer_over_the_part_in_steps_and_leaves_the_part`,
  `a_layer_that_is_no_whole_number_of_steps_ends_on_the_part_top`,
  `a_default_face_over_common_stl_sizes_generates_to_the_part_top`,
  `a_tilted_default_face_steps_down_to_the_part_top_along_the_tool_axis`,
  `an_inch_document_gets_the_same_face_in_mm` and
  `mcp_add_operation_gives_the_same_default_and_a_stated_number_wins`.
  They read the tool's cutting length in place of `FACING_STEPDOWN`. Each
  still checks main's promises: the layer comes off, no move goes under
  the part top, the last level is the part top, and no level bites deeper
  than the seeded step.

**Dropped:** 0.5 mm steps for every new Face. That would set aside the
owner's approved rule, and a 6 mm end mill would take 2 mm of skin in four
passes where its flutes reach in one.

**Cost to change later:** the seed is one function (`seed_face_for_tool`
in `operation/seed.rs`) plus the pins named here.
