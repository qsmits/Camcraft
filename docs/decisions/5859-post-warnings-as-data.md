## #5859 - The post engine carries each warning as data next to its text (item I1)

**Decided.** Each warning that the post engine counts has, next to its
text, an optional data part: the operation key, the kind of verify
finding, the move index and the finding's own blocking state
(`post::WarnInfo`). The engine returns them as `PostOutput.findings`
(`Vec<PostWarning { text, info }>`), one entry for each entry of
`PostOutput.warnings`, in the same order. A warning that a post script or
the engine itself writes has `info: None` (the raw text case). The
`warnings` list, the refusal texts and the blocking decision
(`out.warnings` not empty) do not change.

- **The data rides the `WARN` record.** `Record::Warn` has a new field
  `info: Option<WarnInfo>`. The app fills it where it still holds the
  `Warning` value: `operation::post_warnings` (the mill path) and the wire
  path in `posting_wire.rs`. The CL text keeps `WARN <text>`; the data is
  never written to the text.
- **The engine reads records, through their text.** The hand-over (Inferred)
  expected the in-memory stream to reach the engine as records. It does not:
  the app serialized the records and the engine parsed the text again. Now
  `engine::run_program_with` takes the stream as text or as records
  (`engine::Stream`). Records go through `serialize` and `parse` as before,
  so the program and its rounding are byte for byte the same; then the
  `n`-th `WARN` record read gets the data of the `n`-th `WARN` record given.
  The text writes one `WARN` line for each `WARN` record, in order. If the
  counts differ, no record gets data, and each warning still holds the post
  by its text. No text is matched to find data.
- **One vocabulary of kinds.** The kind names of the verify tool's findings
  moved from `app::mcp::job::finding` to `sim::verify::kind_and_move`, so
  the verify tool and the post warnings name each kind the same way. The
  verify tool's JSON does not change.
- **The shape.** `PostWarning::to_json` gives the verify tool's finding
  shape: `op`, `move`, `kind`, `message`, `blocks_post`. A raw warning has
  `op`, `move` and `kind` null and `blocks_post` true (each engine warning
  holds the post).
- **`op` is the operation key**, as the refusal text names it. The verify
  tool's `op` is the operation's label, which is the key when the operation
  has no label of its own. I3 and I4 must choose which one a client shows.
- **Files over 400 lines do not grow.** `PostOutput` moved to
  `post/engine/output.rs`; the new code is in `post/engine/warn_info.rs`
  and `sim/verify/warning_kind.rs`.

**Dropped.** A parallel list of data in the app next to `out.warnings`
(it needs an index match into a list that also holds the script's
warnings); a new `WARN` syntax or a new record line in the CL text (it
changes the documented stream and what a script sees); replacing
`PostOutput.warnings: Vec<String>` (hundreds of readers, no gain for I1).

**Not in this PR.** I2 (kind names for gate problems and the non-blocking
post warnings), I3 (the UI reads the data), I4 (MCP and CLI show it), and
the document preview (`post_preview.rs`), which still posts its text
stream: its warnings have no data until I4. The app entry points still
return `Err(String)`; the data is in the engine output that each of them
reads.

**Cost to change later.** Low. The data is in memory only: no file format,
no CL text and no MCP answer changes.
