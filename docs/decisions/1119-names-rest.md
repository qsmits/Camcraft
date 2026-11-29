## #1119 - the smaller groups of unnamed controls

**Decided.** The rest of the controls that the full census found, outside
the files of open PRs, take an accessible name:
- a control beside its own label is linked to that label (`labelled_by`
  or `named_by`): Part alignment, about, Relative to previous setup,
  Workholding max rpm, the Wire tool and DXF opening combos, the side
  combo of each contour chain;
- a control with no label beside it takes a short plain name: "Face
  plane", "Points plane", "Angle after landing", "Simulation time",
  "Playback speed", "Issue title", the rotary nose field, and "Material"
  for the material cell of a cutting-data table;
- the typed turn fields share one "Turn" label, so each takes its axis
  ("Turn X", "Turn from previous X").

`fields::combo` now returns its response, so a caller can name it.

**Why.** egui_kittest 0.37 fails a test on each unnamed widget (#658).
With this PR, the count of tests that see an unnamed widget of ours
drops from 250 to 210 (`main` + #4609, measured with the local census).

**Dropped.**
- `boundary.rs` (Clearance, the boundary role combos) and
  `machine_axis_chain.rs` (A axis): PR #4524 and the held machine slice
  of #1122 change those files. They wait for those PRs.
- A test scaffold text box in `tests.rs` (`file_keys_queue_their_commands`)
  is not app UI.

**Cost to change.** Low: names only, nothing visible.
