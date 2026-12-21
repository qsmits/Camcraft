## #7912 - Pins for two seams of Rotary Parallel on a part that is not a shape of revolution

**What was decided.** The two SHOULD-FIX findings of #7328's review are
answered with tests only, in a sibling module
`crates/app/tests/operations/rotary_parallel_non_round_picks.rs` (the parent
`rotary_parallel_non_round.rs` stays under 400 lines):

- the picked-faces refusal of the wrap passes (`rotary_stated::wrap_picks`)
  on the elliptical bar, through `GenerateOperation`, with the round bar's
  picked wall still cut on the laid raster;
- Rotary Parallel's own judge in the radial heights resolver
  (`radial_heights::radial_context`): stated clearance and retract radii on
  the elliptical bar pass the radial gate, `resolve_radial` returns them as
  stated, and the posted program's farthest tip stands on the clearance
  radius.

**Why.** Both seams were already right on main; what was missing was a test
that turns red when they break. Each pin was made red by the reviewer's own
mutation (the guard as `if false && ...`; the closure as
`axis_stated::judged_any`) and then restored.

**Considered and dropped.** A unit test of `wrap_picks` alone: it would not
show that `generate.rs` routes the picks through it. A direct
`radial_context` call alone: the review also asks that the program rides the
stated radii, so the resolver the job reads and the generated path are both
checked.

**Cost to change later.** None in product code. If the wrap passes learn to
read picked faces (#7175 follow-up), the refusal pin becomes the place to
assert the kept faces instead.
