## #6885 - the machine modes and the mode-switch findings are app law

**Decided.**

- `camcraft_app::machine_modes` is the one home of the ribbon's machine modes:
  - `MACHINE_MODES`, the seven-row table `(kind, caption, built-in machine)`, moved out of `crates/ui/src/machine_modes.rs:22-31` byte for byte.
  - `mode_row(kind) -> Option<ModeRow>`, so a caller reads a missing row instead of guessing one.
  - `SwitchFindings { kind, target, affected, unfit, post }`, the typed result of a switch.
  - `switch_findings(world, kind, target) -> SwitchFindings`, the unfit-operation walk that was in `set_machine_mode` (`crates/ui/src/machine_modes.rs:94-114`) plus the post reading that was `post_unfit_for` / `post_mismatch` (`:145-158`).
  - `SwitchFindings::lines()`, the wording of the prompt, so the two surfaces show the same sentences.
- The UI keeps the held prompt (`ModeSwitch` with `caption`, `machine` and `facts: SwitchFindings`), the answer, and the one undoable `LoadBuiltinMachine`. It reads the table and `post_mismatch` from app by re-export and keeps no copy of the analysis.
- MCP `load_machine` reports `switch_findings` in its answer: `kind`, `affected`, `unfit`, `post`, `lines`, `fits`. It is `null` when the call cleared the machine, because nothing is left to judge. The reading is the app function, after the mount's one undo step.
- One behaviour change, gated by a test: a kind with no mode row now says so in the status strip ("machine mode: no mode switches to a waterjet cutting machine - no built-in machine ships for it") instead of returning silently. A click that changes nothing without a word is the failure this repo fears most; `Waterjet` is the only kind without a row, and it ships no machine.
- The status quo agreement is pinned, not assumed: `the_findings_name_the_operations_the_post_refuses` mounts the machine and shows that `posting_family::misfit` refuses exactly the operations that the findings named, and that `posting_family::family_at_post` (`crates/app/src/posting.rs:1166`) is the law the post refuses on.

**Why.** The Prime Directive: a mode that is silently wrong is the worst failure. The table and the findings decide what a mode switch leaves unfit, and two copies of that law can disagree. The UI prompt said one thing; MCP said nothing at all. The issue is the maintainer's P1 work package WP10 of the #6875 audit, and "done" means both surfaces report one app answer.

**Dropped.**

- Moving the held prompt (`ModeSwitch`) into app. It is ephemeral UI state on `State` (`crates/ui/src/state.rs:2238`), not document data; app would carry a UI lifetime. `SwitchFindings` moves, the prompt reads it.
- Reading the *target* setup's post in `post_unfit_for` instead of the active setup's. That is a behaviour change with no defect behind it, so the old reading moved verbatim. It is owed polish for the day a mode switch edits a setup that is not the active one; the decision file of that PR carries it.
- A struct-typed table row. Fifteen UI sites read the `(kind, caption, machine)` tuple; the move needed no change to them, so the diff stays at the law.
- A second MCP-only findings function. `switch_findings` is parameterised by kind, so the pre-mount prediction and the post-mount reading name the same operations. One function, two callers.
- Judging a user's own post file. Its dialect is not known before the post, and the existing law already says so.

**Cost to change.** A new mode row is one line of `MACHINE_MODES` plus the machine it names. A different unfit law changes `switch_findings` and its pins in `crates/app/src/machine_modes_tests.rs`. A different prompt wording changes `SwitchFindings::lines()` and its pin, and the MCP reply follows it.
