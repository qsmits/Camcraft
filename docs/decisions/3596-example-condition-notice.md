## #3596 - A notice, not a refusal, for an EXAMPLE condition row

**What was decided.** The post engine gives a second list in its result,
`PostOutput::notices`: diagnostics that do not block the post. Its first
and only entry is the EXAMPLE condition row: for each operation and each
`PARAM EdmCondition` whose row in the machine file has notes that start with
`EXAMPLE` (case and leading blanks ignored, the rule of the Sodick wire
posts), one notice names the operation and the row. The app adds the
notices to `Posted.warnings`, the list that already does not block (the
post/machine mismatch warning is there). The UI shows that list as it
shows the mismatch warning: the status line says "WARNING - see Issues"
and the Issues card has the text under "Post warning". The program bytes
do not change.

**Why.** Each `message()` of a post script and each `WARN` record goes to
`PostOutput::warnings`, and the app refuses a program when that list is not
empty (`posting.rs`, `posting_per_op.rs`, `posting_mounts.rs`,
`post_preview.rs`). A warning there would block every first post on the
shipped Sodick ALC400G and AQ600L starter files, which #3214 made post on
purpose (the review of PR #6805 reproduced this). The rule reads the machine
JSON and the stream only, so it lives in the post crate
(`post/example_condition.rs`), and `engine.rs` gets one call.

**Considered and dropped.**
- A script-side notice API (for example a `notice()` function for the
  `.cps`): dropped. The EXAMPLE rule is the same for each wire post, and a
  script that forgets the call would show nothing. The engine rule covers
  every wire post, the generic `wire-iso` one too.
- Find the rows in the app from the operations' parameters: dropped. The
  issue asks for the diagnostic in the post result, and the post stream is
  what was posted (the rough's condition and each skim's).
- Also name the `edm.example_values` of #3597 (guide heights, AWT) as
  notices: dropped from this PR. The wire posts already write those warnings
  into the program, and #3596 asks only for the condition row.

**Cost to change later.** Small. Another non-blocking diagnostic pushes to
`notices`; the app already carries the list to the UI.
