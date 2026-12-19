## #7534 - the hidden "DEBUG Operation graph" pane (read-only)

**Decided.**
- The setting is a per-user preference, as #7382 did it: the key
  `debugOpGraph` of `prefs.json`, written only when on. The Settings row
  "DEBUG Operation graph" is on the Tools and import page, after "DEBUGGING
  V2 PATHS". Off by default. Cancel puts it back, Restore page defaults turns
  it off. It is not a command: it is not a document change.
- (Superseded after the maintainer's test: the pane is now a dock panel
  under View > Panels, see `7534-op-graph-pane-dock.md`.) The pane is an
  egui window (the kit window of the shell), not a new dock tab. A dock tab would change the workspace file format and the place rules
  (`engine.rs`, `places.rs`). The window is closed on a fresh State. Its
  door is a small button "Operation graph" in the status strip. The door is
  not built while the setting is off, and the window code returns at once.
- The data model and the provider seam live in `camcraft-app`
  (`operation::stage_trace`): node name, role (input or stage), input
  summary, output summary and one result: `NotAvailable`, `Ran` or
  `Refused(reason)`. A `StageProvider` answers for one node; `NoStages`
  answers for none. With `NoStages`, each node of the 2D Pocket graph shows
  "not available", never a pass. Only a provider can say `Ran`.
- The graph is drawn with the plain egui painter and labels. No new
  dependency: no graph widget crate.
- The first version draws `OpType::Pocket` only. Another kind of operation
  shows "no stage graph for this kind of operation yet".

**Corrections to the issue text** (decided by the maintainer session):
- No side branch. `side/path-kernel` takes no new sub-PRs (AGENTS.md
  **Side branch**, **Path kernel on main**). This PR goes to `main` off
  `origin/main`.
- The v2 stage code (`plan_level`, `kernel_pocket.rs`) is not on `main`.
  It lands with the final merge PR of worker-2. This PR does not depend on
  it and does not touch `crates/pathkernel` or
  `crates/motion/src/machining2d`. No hook is added there, so there is
  nothing to tell worker-2 yet.
- The wiring of the provider to the real stages is the follow-up issue #7536.

**Why.** A debug pane that reads nothing yet is safe and reviewable on its
own, and the follow-up only adds a provider.

**Dropped.** A graph widget crate (Snarl style): it needs a maintainer
decision for a new dependency, and a read-only version does not need it. The
sheet metal editor gave the idea only (node, typed ports, one error for each
node); no code was copied.

**Cost to change later.** The provider seam is one trait; the wiring PR adds
an implementation. The window can become a dock tab later without a change of
the model.

**Review fix (m3-talice, head 392f283a2).** The result line of a node took its
grey from a `Color32::from_gray` literal, and the `theme_files` colour scan
refused it. The grey now comes from the theme (`theme::current().text_dim`,
the same source as the status strip chips). A refused node keeps the error
colour of the egui visuals. No node ever takes a "pass" colour.
