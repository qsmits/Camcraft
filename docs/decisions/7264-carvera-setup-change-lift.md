## #7264 - Carvera lifts Z to the work clearance before a setup-change stop

**Decided.** When the Carvera post writes a setup-change stop (`SetupChange`
with Optional stop or Program stop), it first writes `G0 Z<h>` in the work
offset, where `h` is the section's clearance plane, else its retract plane,
and never lower than the last Z the program wrote. With neither plane
stated, it refuses the stop by name (a counted warning that names the
operation) and writes neither the setup note nor the stop. An ordinary
operation stop (no `SetupChange`) is unchanged. Pinned in
`crates/post/tests/script_wcs/setup_change.rs` (the shared pin, the
empty-name pins, the lift from cut depth, "never down" and the refusal).

**Why.** #1647 requires each `afterModes` mill post to lift Z and name the
next setup before a setup-change stop. Making the Carvera an `afterModes`
post (this PR) brought it under that law. The Carvera post already
declines to guess a `G53` height (its footer: the public sources state no
safe retract height for a machine-coordinate move), so the work clearance
is the one stated height. It is the same height the post already uses for
its first X/Y traverse (#1616, `traverseZ`), and the same rule as the
Heidenhain post and the unhomed grblHAL / TinyG case.

**Dropped.** A `G53 G0 Z<machine.safeRetractZ>` lift as in grbl and
grblHAL: rejected, because the Carvera post states no machine-coordinate
convention and the firmware's own clearance height is a controller
setting. Writing the stop without a lift when no clearance is stated:
rejected (Prime Directive - the operator would re-clamp under a tool at an
unknown height).

**Cost to change.** Small: one branch in `afterOp()` of
`assets/posts/carvera.cps` and its pins.
