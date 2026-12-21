## #5859 - Gate problems and non-blocking post warnings get stable kind names (item I2)

**Decided.** Each problem of the post gate names the clause that found it,
and each non-blocking warning of a written post names its kind. The texts,
the refusal texts and the blocking decision (`GateReport.problems` not
empty) do not change.

- **One list of kinds, next to `GateReport`.** `posting::GateProblemKind`
  has one kind for each clause that adds problems today (29 kinds, from
  `model_fidelity` to `empty_program`), and `posting::PostWarningKind` has
  the three kinds of `Posted.warnings`: `post_mismatch` (#6132),
  `example_condition` (#3596) and `yaw_bake` (#6771). Both live in
  `crates/app/src/posting_gate_kind.rs`, with `GateReport`, which moved
  there from `posting.rs`. No new refusal and no new warning.
- **The kind is a clause, not a finer cause.** A clause that adds several
  kinds of text (for example the plasma laws) has one kind. A finer kind
  can come later as a new name; a name that exists does not change.
- **Each place that adds a problem names its kind.** `GateReport.add`,
  `add_first` and `add_once` keep the text and its kind together, in
  `verification_report_by` and at each entry point (`preview::gate`,
  `post_mounts`, `post_per_op`). `GateReport.problems` stays a public
  `Vec<String>`, because many callers and tests read it.
- **Fails closed.** The kinds are a private list beside `problems`. If a
  caller pushes a text to `problems` without its kind, the two lists are
  of unequal length, and then no problem has a kind (`kind_of` gives
  `None`). A problem never gets the kind of a different problem, and the
  kind is never used to decide blocking. The same holds for
  `Posted.warning_kinds` beside `Posted.warnings`.
- **The JSON shape is the verify finding's.** A gate problem is
  `{op: null, move: null, kind: "post_gate", gate_kind, message,
  blocks_post: true}` (`posting::gate_finding`); verify sets `op` and
  `ops` for a problem that names its operations (#4812, `problem_ops`,
  whose indices move with the problems when an entry point adds its own
  problems ahead of them). A warning of a written
  post is `{op: null, move: null, kind, message, blocks_post: false}`
  (`Posted::warning_findings`).
- **`kind: "post_gate"` does not change; `gate_kind` is added.** Clients
  and tests match `kind == "post_gate"` to find the gate problems in the
  verify findings. A finer `kind` would break them. So the verify tool
  keeps `post_gate` and adds `gate_kind`, and the gate object of
  `verify` (and of the script API's `cam.verify()`) adds `problem_kinds`,
  in the order of `problems`. The MCP reference row of `verify` says so.
  The warnings of a written post have no earlier kind, so their `kind`
  is the fine name.

**Dropped.** Changing `GateReport.problems` to a list of typed entries
(hundreds of readers, for no gain in this item); a finer `kind` in place
of `post_gate` (breaks clients that match it); a kind from the text of a
problem (the fault that #5859 removes); one kind for each text that a
clause can add (many new names, and not a list a reviewer can read).

**Not in this PR.** The `post` tool answer and the CLI still give the
warnings of a written post as the text `warning`; the data is on
`Posted` (I4 shows the structured findings in MCP and CLI). A refused
post is still `Err(String)`. The export gate #5764 is not touched.

**Cost to change later.** Low. A new clause adds one kind. The names that
clients read (`gate_kind`, `problem_kinds`) are pinned by a test.
