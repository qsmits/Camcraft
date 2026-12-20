## #2587 - simview window, slice (a): the check findings as data

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The scope question on the issue (sn3ro, 2026-12-09) has no
maintainer answer. The maintainer can overturn each point below.

1. **Split.** #2587 is worked as three slices: (a) the findings of
   `camcraft-sim check` as data in the `camcraft-simview` lib, (b) a play
   seed without the World, built from the NC program and the machine
   file, (c) the window over (a) and (b). This PR is slice (a) only. Each
   placement of the window needs it. The PRs say `Refs #2587`; the issue
   closes with (c).
2. **Placement (for (c), not done here).** `camcraft-simview` stays free
   of UI by default. The window goes behind a Cargo feature of the same
   crate, as `crates/ui-kit` gates its `gallery` window. This slice adds no
   dependency and no feature.
3. **No `docs/decisions/2574`.** The issue cites it, but it is not on
   main. This file records the #2587 decisions.

**Decided in this slice (a).**

- `check::report::Finding` is public: `kind` (`Pass`, `Fail`,
  `NotJudged`, `Note`), `check` (`None` for a note), `lines`
  (`NcLines::One`, `Block` or `List`, 1-based), `at` (`Position`: x, y,
  z in mm and its `Frame`: `Stock`, `Part { a }` or `Machine`), and
  `message`: the text that the report prints after `check: `.
- `Report::findings()` and `Report::withheld()` read them;
  `check::judge(&Args)` is public, so a caller runs the checks without
  the printout. `Report::text()` is now a formatter over the findings, and
  its output is byte-identical to before. The existing suites pin it, and
  a new test compares the lib's text with the binary's output.
- **NC lines are read from the message, in one place**
  (`NcLines::of_message`). Each check already writes `line N: `,
  `lines A-B: ` or `lines A, B: ` first. The parser takes only these forms
  and gives `None` for anything else, so it never guesses a line. The
  alternative, an explicit line argument on each of the ~60 calls,
  changes every check for the same result. That is left for when a check
  needs a line that is not in its text.
- **Position** is set only where the check knows it: the stock rapid and
  holder hits (the frame of `--stock`, or the part frame of an indexed A
  section), the URDF limit finding and the machine-model collision
  (machine coordinates). These calls use the new `Report::fail_at`.
- **No time.** No check knows the playback time of a move. Slice (b)
  maps an NC line to its playback position. Time is not guessed here.
- **The cap stays.** At most `CAP` (40) failures are kept per check, as
  in the printout, and the rest are counted in `withheld()`. A long
  program cannot grow the list without bound. The window shows the count.
  The cap is now counted by the finding's check field, not by
  substring matching on the printed line. The two counts can differ
  only past 40 findings, when a message holds the text ` <other check>: `.
- **No shared shape with #5859.** The app's `mcp/job/finding.rs` is
  app-side, and simview must not depend on the document engine
  (decision 6868). The field names here are our own.

Provenance: our own API over our own report format.
