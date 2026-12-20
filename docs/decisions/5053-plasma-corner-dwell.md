## #5053 - Plasma path rules: dwell at a sharp corner

**What was decided.**

- The corner rule of #4583 takes an optional `dwell` in seconds
  (`CornerRule.dwell: Option<f64>`). `None` is the default and lays the
  cut exactly as before: no record, no stamp change, no file key.
- The dwell stands at the first pass of the ride over each ruled corner,
  at the arc length where the corner projects onto the cut. The lit piece
  is split there, and the dwell follows the last move that ends at the
  corner. A seam that passes the corner twice (an overcut, a run-on)
  dwells once.
- The CL record is neutral: `PlasmaCut.dwells: Vec<TorchDwell { at, secs }>`.
  The `.cl` dump writes `; DWELL <ms>` after its move, before the signal
  ends and the `; TORCH OFF` that close there. The stream writes
  `DWELL <ms>`. Both are read by one parser (`cl::parse_torch_dwell`). The
  project cache writes `dwells: [{ at, seconds }]` in the plasma record,
  absent when empty. A dwell is legal only after a lit move of a torch
  span, one per move, 1 ms to 60 s (the CL's existing statable-dwell law
  of the center-punch marks, `mark_dwell_ok`).
- The post hook is a new `onTorchDwell(seconds)`. The engine refuses a
  `DWELL` by name when the script has no hook, and when no torch is lit.
  The Tormach PathPilot plasma post writes `G4 P<seconds>`; it writes
  nothing in a skipped cut (#4589) and refuses a dwell under G41/G42.
- The door refuses a dwell that is not finite, zero or less, under 1 ms or
  over 60 s, by name. The generator refuses a dwell at a looped corner
  (#4584) by name.
- The UI adds **Corner dwell** (switch, default 0.25 s when turned on) and
  **Corner dwell time** under the corner rule on the Passes tab.

**Why.**

- `onDwell` exists for canned cycles (between `onCyclePoint` and
  `onCycleEnd`), and mill and lathe posts define it. A separate hook keeps
  a cycle dwell and a lit-torch dwell apart, so a post never writes one
  for the other, and the refusal names exactly what is missing.
- `Option<f64>` rather than `0 = off`: the MCP patch round-trip refuses a
  nested key that does not come back, so a literal `0` would read as an
  unknown key if `0` were skipped on save. With `Option`, `null` clears
  the dwell and `0` is refused by name as no dwell.
- The op stamp hashes the rule's `Debug` text. A hand `Debug` for
  `CornerRule` prints `dwell` only when set, so every rule saved before
  #5053 keeps its stamp and its cached cut stays current.
- A corner loop replaces the sharp corner with a loop in the scrap, so
  there is no one point to stand at. A refusal is visible; a silent skip
  is not.

**Considered and dropped.**

- Reusing `onDwell`: dropped for the reason above.
- A conditional project-file version step for the new keys: #4583's path
  rules, THC spans and signals took the additive law (absent = none)
  without a step, and the dwell is a key of the same rule. An older build
  reads a dwell file without the dwell and regenerates its cut without a
  dwell; the dwell adds no motion, so the cut stays geometrically the
  same. Step the version if the maintainer wants old builds to refuse the
  file.
- A `.cl` dump version step (v5 to v6): the reader ignores the version
  line, so a step would protect no reader.
- Adding the dwell time to the sheet report's motion time: not part of
  this issue's scope.

**Cost to change later.** Small: the record, the hook and the DTO key are
each one place (`cl/torch_dwell.rs`, `post/cnc_torch.rs::dwell`,
`plasma_rules_dto.rs`).
