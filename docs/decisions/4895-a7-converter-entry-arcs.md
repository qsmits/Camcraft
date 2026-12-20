## #4895 - Step a7: the converter keeps the entry arcs as G2/G3 (#7438)

**Decided.**

- This step is issue #7438, the converter part of step a7 (design
  `docs/design/path-kernel-k0-rev3.md` 4.6: "If the converter needs a
  change, that change is its own issue (one issue changes one shared
  stage)"). It changes one shared stage: the converter of
  `camcraft-motion` (`crates/motion/src/kernel_emit/`). No kernel stage
  changes. The fit stage itself (stage 8 of 4.6: `Stage::Fit`,
  `FIT_NOT_REACHED`, `FIT_CHORD`, biarcs and the `arc_fit` law on the
  controls) is not in this step and stays open.
- An entry with exact arcs (`Entry::arcs()`, step a1: one arc for each
  half-turn of the helix, then the flat circle as two half arcs) is written
  as one G2/G3 move for each arc, in place of its sampled descent and lead.
  The sense is the sign of the sweep (G3 for a positive sweep). A helical
  arc (its depth changes) is one helical G2/G3 move, with Z linear in the
  sweep.
- Feeds: a helical arc runs at the ramp feed, a flat arc at the cut feed
  (#7438: "the helix and the ramp use the ramp feed; the flat circle uses
  the cut feed"; design 4.3, "the helix and a ramp move at the ramp feed").
  An entry without arcs keeps its chords: a `Helix` or `Ramp` kind at the
  ramp feed, each other kind at the plunge feed as before. The lead and
  the approach do not change.
- `EmitFeeds::new(cut, plunge, ramp)` takes the ramp feed as a required
  third value (refused by `BAD_FEEDS` when it is not positive and finite).
  No default: a missing ramp feed must not silently run the helix at the
  plunge feed again.
- Two checks, both exact bounds (no sampling), against the fit tolerance
  `ENTRY_FIT_TOL` = 0.005 mm. The number is in the design (4.6, "the fit
  tolerance 0.005") and in #7438 ("fitted within 0.005 mm of the kernel's
  arcs"). It is not a new number.
  1. The arcs replace the proved chords only where those run along them.
     Each chord point is on its arc within the tolerance. The points go
     forward from arc to arc, and every arc end is reached. Each chord's
     sagitta `r (1 - cos(d / 2))` plus its worse point error is within the
     tolerance. The arc is then never farther from the proved chords than
     0.005. The entry stage samples at that same tolerance, and its room
     check (`circle_clears`) holds the exact circle.
  2. Each move, as the path reads it (lattice centre, radius from its two
     ends, sweep, Z linear in the sweep), is within the tolerance of its
     exact arc. The bound is `|c' - c| + |rho - r| + r |theta' - theta| +
     |z' - z|`, each term at its worse end. This also measures where the
     tool stands, so a tool off the start of the first arc fails the bound.
  A failure of either is the refusal `ENTRY_ARC_FIT`. A move that the path
  would write as a straight line (an arc under the 0.001 arc floor of
  `camcraft-cl`) is the refusal `ENTRY_ARC_CHORD`. An entry arc is never a
  silent chord, and the converter never falls back to the chords without
  saying so.
- Refusal, not a fallback to the chords, on a failed fit: design 4.6 names
  refusals for this case (`FIT_NOT_REACHED`, `FIT_CHORD`). A fallback would
  post G1 chords on a round entry where the maintainer asked for arcs.

**Why.** #7438 and the a1 decision (`4895-a1-exact-helix.md`: "the G2/G3
output of the arcs is its own issue") ask for it. The converter wrote the
helix as chords at the plunge feed.

**Old planner and default.** `kernel_emit` has no caller outside its own
tests and the motion kernel laws (`crates/motion/tests/kernel_laws/`). No
old planner and no app path calls it (the module doc says so, and
`check_engine` refuses the phase-1 kinds under `CAMCRAFT_PLANNER=new`).
The output of the old planner and of each operation on the default
planner cannot move. Posting of the kernel route stays held. There is no
default flip.

**Dropped.**

- Sampling the fit at 0.05 mm (4.6 "Hausdorff, sampled at 0.05 mm"): the
  closed-form bounds are exact and need no sample count. A sample count is
  also unbounded for a huge radius.
- Quarter-turn runs as for circle cuts (`arcs.rs`): the measured facts in
  the design are half arcs ("flat circle = two half arcs"). One move for
  each kernel arc keeps the kernel's form.
- `EmitFeeds::new(cut, plunge)` with the ramp feed defaulting to the
  plunge feed: a silent default.

**Checked by numbers, not by proof.** For a chord of a circle with a half
angle up to 90 degrees, the distance between the arc and the chord at the
same fraction peaks at the middle (the sagitta). This was checked
numerically (2000 angles x 2001 fractions, excess 0). The check refuses
chords that span more than a half turn.

**Moved readings (kernel route only).** The motion kernel law
`k4_order_link` converted its helix entries at an entry-stage chord
tolerance of 0.01. Those chords sit up to 0.01 inside the arcs, so the
converter refused them (`ENTRY_ARC_FIT`). The fixture now samples at the
design's fit tolerance 0.005, as the a1 controls of the same stage do
(`helix_entry`: "chords within the fit tolerance"). With the flat circle
as two G3 arcs, the full-width feeds inside the disc and the dog bone went
from 3 to 1, at the same place under the last helix turn. The measure
counts moves: chords at 0.005 give 4. `over` went from 3484 to 3461
(disc) and from 2564 to 2541 (dog bone). `worst` stays 180. The entry now
reads as a helix (arcs), not a ramp (chords). No other kernel law moved.

**Waits for the maintainer.** No new number. One question: a recipe that
runs the entry stage with a chord tolerance above 0.005 gets each helix
entry refused by `ENTRY_ARC_FIT`, because the exact arcs would leave the
proved chords by more than the fit tolerance. Recommended: keep the
refusal, and have the recipes (a8, a9) sample entries at the fit tolerance
0.005, as the a1 controls do. The other option is to trust the exact-circle
room check of the entry stage (`circle_clears`) and drop the chord check.
That is looser. The ramp feed value itself is the caller's (the
operation's `ramp_feed`); the converter has no default.

**Cost to change later.** The two bounds and the refusals are in one file
(`entry_arcs.rs`). A fallback to chords would be one branch in
`Pen::entry_arcs`.
