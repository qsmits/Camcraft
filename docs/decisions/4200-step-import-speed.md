# #4200 - STEP import speed: no doomed deviation sweep

**What was decided.** One speed change, which keeps the verdict of every
pass; and one guard on the input:

1. `crates/kernel/src/mesh_deviation.rs` gained `measure_probe`: a
   `measure_within` sweep that stops as soon as a certified bound makes the
   exact final acceptance expression `bound + SNAP_MOVE_MM > tol_mm` true.
   `machining_mesh::planned()` uses it only on a pass that can still replan
   finer. The stop test is the same expression as the caller's `judged`
   check (#4632). A pre-subtracted `tol_mm - SNAP_MOVE_MM` cutoff was
   dropped: it is not equivalent in floating point and could stop the probe
   while `judged` was still exactly the tolerance. A sweep that does not
   stop is the full sweep. A stopped sweep always takes the replan branch,
   and the finer pass measures in full. The handed-out mesh and its figures
   are what the full sweep gives. A refusal text can name a partial figure
   only where the replan is not possible because the largest figure is not
   finite.
2. `crates/geometry/src/step.rs::read()` refuses a `chord_cap` that is not a
   finite positive length before any pass, and `EdgeGap::loose_chord_mm`
   gives no looser chord for such a chord. Before, the early loose start
   could turn a chord of 0, -1 or -inf into a mesh at 0.02 mm (review of
   #4632).

**Dropped: the early loose start (maintainer requirement 1 on #4632).** The
first version of this PR started the import at the edge-gap chord when
`EdgeGap::loose_chord_mm(chord_cap)` was `Some`, without the fine pass. This
cannot be proven to keep the verdict of `main`, and two cases show that it
does not:

- `EdgeGap::widest_mm` is an upper estimate. `raised_edge_gap` divides a
  raised edge tolerance by 1.5, but the reader raises some edges by a margin
  of 3. Thus the figure can be two times the real gap. A file whose real gap
  is under the chord can have `widest_mm` over it. `main` meshes such a file
  at the fine chord; the early start meshed it at reduced accuracy.
- The fine pass can refuse a solid for a reason that does not loosen
  (`Lenient`, `EdgeNotSampled`, `FaceLeftOut` without `keep_open`,
  `NotWatertight`, `Volume`, `TooLarge`), or go over the facet budget, before
  a loosening refusal. `main` then refuses, or coarsens for the budget. The
  early start skipped that pass and could import the file at reduced
  accuracy.

The importer now meshes the first pass at `chord_cap` always. Only a
`FaceCapped`, `EdgeCapped` or `Deviation` refusal of a pass loosens the
chord, as on `main` (#2976). The default-lane tests in
`crates/geometry/tests/step_edge_gap.rs` pin this on the checked-in
fixture `edge_gap/edge_gap_018_stated_010.step`.

**Why the probe.** On the reporter's rotor file (#4200, not in the
repository), the deviation sweep of the first fine plan took about 126 s, and
the probe stopped it after 13.4 s (the contributor's readings, Windows x64
release). The replan decision needs only "the judged deviation is over the
tolerance", not the exact figure. The deviation sweeps are 88-95 M samples,
about 15 per triangle.

**Time figures.** The contributor measured the rotor at about 643 s before
and 423.6 s after, with the early loose start and the probe together. The
early start is now dropped, so the rotor time of this head is not measured.
It is more than 423.6 s and less than about 643 s. The rotor stays over the
300 s watchdog bound, and #4200 stays open.

**Considered and dropped.**
- The early loose start: see above.
- Raising the 300 s import watchdog: the maintainer's bound, not ours to
  move.
- Speeding the sweep itself (position-only NURBS evaluation, per-face
  parallelism): neither keeps the golden figures byte-identical.
- Probing the last pass (replan impossible): the refusal text would
  report a partial figure; the pinning tests hold the full one.
- Probing `mesh_redivide`'s per-face measure: it needs the exact bound
  to choose its candidates.
- The rotor watchdog test (`rotor_import_completes_inside_the_watchdog`):
  removed. Without the file it passed with no import, and with the file it
  failed. The known-fail marker does not accept a geometry binary as its
  target. The rotor readings stay in the PR body; the kernel bench row
  `rotor_step_profile_bench` still reads the file when it is given.

**Cost to change later.** `measure_probe` is one extra entry point on
`measure_inner`; dropping it returns `planned()` to one line. The chord guard
is one check at the top of `read()`.
