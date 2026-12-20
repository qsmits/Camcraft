# 7729 - the probe log import and its decisions

## #7729 - ImportProbeResults, the FN 16 parser and the MCP tool

**What was decided.** The choices this branch made without an order, with
what each would cost to change.

**1. The parser lives in `crates/post` and the grammar is self-specced.**
`crates/post/src/post/probe_log.rs` parses lines of `OP <cycle> K
<measure> X <x> Y <y> Z <z>` (keys in any order, any case, all required).
No control publishes a machine-readable FN 16 printout format, so the
grammar is our own, documented in the module, written from Heidenhain's
published documentation of the F-PRINT log (behaviour only). A line whose
first token starts with `;` is a comment (the F-PRINT header convention)
and is skipped; a log of only comments refuses as "no measurement lines".
It shares
`ProbeSample` with the #485/#7728 work so a writer and this reader stay
aligned. Cost to change: one module plus its tests; the join code reads
`ProbeSample`, never the text.

**2. The component lives in `operation/probe_results.rs`, not in
`schema.rs`.** `schema.rs` is 1203 lines, past the 400-line law. The
`failure` module is the precedent: a component whose reader sits beside
its computation (`operation/failure.rs` re-exports a schema component;
here the component itself lives in the operation module). Cost to change:
one `pub use` line and the file's location.

**3. The join is strict: every K joins, and every measuring touch is
measured.** A logged K the operation does not have refuses by name; a
measuring touch the log does not state refuses by name; a touch the path
does not state sane refuses. A partial log stores nothing. Dropping the
strictness was considered and refused: a deviation table missing one K
reads as a full measurement to the operator, and a silent wrong answer is
the worst failure (Prime Directive). Cost to change: the two set checks
in `join_probe_results`.

**4. The logged numbers are work coordinates, and the mapping is
scale, sign-undo, datum placement.** The control reports trips relative
to its active datum. The import scales the log to mm (an inch log says
so), signs back the axes the machine states inverted (#392), then maps
`p_model = pos + R * w` with the WCS entity's placement - the same frame
the post's WCS context reads (`posting.rs wcs_context`). A tilted WCS
(`offset_frame` `Rotated`/`NonFinite`) refuses by name; a flipped WCS
refuses because probing through one is refused at the verification gate
(#1720), so its log cannot be mapped. Cost to change: `map_sample` and
the two match arms in the command.

**5. The deviation is `(measured centre - nominal trip) . n_out - r`.**
The measured ball centre is `model + r_eff * n_out` with
`r_eff = probe tool diameter / 2`; the radius cancels in the dot product,
so the stored number is the surface offset alone. Positive means the
measured surface stands outward of the nominal trip: more material than
the model states. The nominal trip is `moves[touch.index].to` and the
outward normal is the negated travel direction of that touch
(`cl/touch.rs`). Cost to change: the formula in `join_probe_results` and
its pins.

**6. `units` is an optional argument; the default is the document's
unit.** The MCP tool states `"mm"` or `"inch"`; with no argument it reads
`units::of(world)`, so a document set to inch reads an inch log without
an argument. Every stored number stays mm (the internal law); the record
and the project file keep the unit word so a reload reads the raw
numbers back as they were logged. Cost to change: the handler's match.

**7. The project file writes an optional key: no version bump.**
`probe_results` is an `Option` key of `OperationDto` with
`#[serde(default, skip_serializing_if = "Option::is_none")]`, the `area`
and `failure` precedent: older files load, and a file without the record
keeps its bytes. Cost to change: the DTO and its two wiring lines.

**8. Refusals read as-is (`CommandError::Needs`); a file that cannot be
read is `Invalid`.** A parse, join or frame refusal names the file and
the reason exactly as the user must read it; `Needs` displays without a
prefix. Cost to change: the two `map_err` calls in the command.

**9. The MCP tool takes `file`, and gets its own FilePathAccess row.**
`import_probe_results` reads the log path argument `file` (not `path`),
so `live.rs` carries one gate row for it. The local prompt generates its
own line from the tool table (no edit); the site guide gains one row;
`docs/agents/mcp-tools.md` regenerates with the reference command; the
drift suite's Gate map names the new module. Cost to change: the four
doc-side touches if the name changes.

**10. `DeleteOperation` snapshots the results like the failure record.**
The data leaves with the operation on delete and comes back on undo, the
`failure` precedent one line each in `create.rs`. Cost to change: the
three lines in `DeleteOperation`.

**Why.** Issue #7729 asks for an undoable `ImportProbeResults` command
and an `import_probe_results` MCP tool: a control that runs a probe cycle
prints its trips (FN 16 F-PRINT); the document must turn them into model
points and normal deviations, store them on the operation, and undo the
import exactly.

**What was considered and dropped.** Storing per-K results on the tool
rather than the operation (dropped: the measurement belongs to the cycle
of one operation). Guessing the unit from the numbers (dropped: an inch
log of small trips is indistinguishable from a mm log; the unit is
stated or taken from the document). Mapping through a tilted WCS (dropped:
the post refuses probing through one, so the import refuses too). A lenient
join that stores the K's it has (dropped: see 3).

## Review fixes - the clean review of head f680a6344 (#7744, qsmits)

The review was clean (0 BLOCKER, 3 SHOULD-FIX, 3 NIT). The three
SHOULD-FIXes are demonstrated defects of new code, so this branch fixes
them before the merge; the NITs ride along where they are one line.

**11. Undo restores the results the operation carried before the import
(SF1).** The command snapshots `probe_results_of` at construction (the
`set_wcs` precedent: capture at construction, undo restores the snapshot,
the command stays immutable) and `invert` sets the snapshot back; `None`
means the operation carried none, and undo removes the component then.
Import A, import B, undo once now restores A - the old `invert` deleted
the component and lost A. Pin: `probe_import.rs`
`a_second_import_and_one_undo_restore_the_first_results`. Dropped:
capture inside `apply` with a `RefCell` (the review's literal words "at
apply time"): `apply`/`invert` take `&self`, and the MCP flow builds and
executes adjacently, so the construction snapshot restores the same
value; the immutable snapshot is the codebase's own idiom.

**12. One log states one cycle: mixed OP numbers refuse (SF2).**
`join_probe_results` refuses a log whose lines mix `OP` numbers, by name
(the printout of one probe cycle has one OP). The import note names the
OP it joined, so the user can compare it with the cycle. Pin:
`a_log_that_mixes_cycle_numbers_refuses_by_name`. Dropped: comparing the
log's OP with the operation's document number - the control prints its
own cycle number, which need not equal the document name or index; the
note serves the comparison instead.

**13. A deviation beyond 100 ball radii refuses; beyond 10, it notes
(SF3).** A stylus cannot state a deviation more than 100 `r_eff` from the
nominal trip: that is a unit error (an mm log read as inch) or another
log, and the review's own example (a -927 mm deviation on a 4 mm ball,
read as inch) refuses. The join refuses by name and points at the unit.
A deviation beyond 10 `r_eff` but within 100 stores, and the import note
says "check the unit the log was read in". The tool text and the guide
line tell the user to state the unit the control printed (its
display-unit setting; manual 737759-23 p338). Pins:
`a_unit_error_refuses_when_impossible_and_notes_when_suspicious`.
Dropped: the review's alternative bound (tolerance x 1000) - the cycle
tolerance is a fitting number, and a real blank offset can exceed it on a
small probe; the ball radius is the physical scale of a stylus reading.

**14. A 10 MiB read limit with a named refusal (NIT a).** The command
bounds the log file before it reads (a cycle printout is a few hundred
kilobytes). Pin: `an_oversize_log_refuses_by_name`. Dropped: a streaming
parse with a budget - the bound is the protection; the parser needs no
change.

**15. The format-file guidance is in the tool text and the reference
line (NIT b).** The control prints the lines its format file states: the
format file must print the OP/K/X/Y/Z lines, and the printout closes at
END PGM or M_CLOSE, so a program that stopped early gives a partial log
(the K-set check refuses it). The tool description and
`docs/agents/mcp-tools.md` carry it. The site guide's row stays a listing
row: no other row in that table carries description text.

**16. Stale results after a regeneration (NIT c) - noted, not fixed.**
Regenerating the operation with other parameters can leave imported
results that no longer match the path; the join's sanity check refuses a
log against an unsane touch, but nothing marks results stale today. The
fix belongs to the issue that adds a reader of the results (they are
write-only until one exists). Recorded here and in the PR comment.

**17. The read is bounded by the reader (SHOULD-FIX 1 of the #7744
review, refines 14).** A metadata check refuses only a file whose stated
size is already over the limit; a file without a stated size (a FIFO, a
controller log still printing) passes it, and an unbounded read of such
a file would consume the machine. The reader now bounds its own read:
`take(MAX_LOG_BYTES + 1)`, and reading past the limit is the refusal by
name. The metadata check stays as the quick early refusal of a large
regular file. Pin:
`a_log_that_grows_past_the_limit_refuses_by_name` (a FIFO on unix).
Dropped: the streaming parse with a budget (14 dropped it too) - the
bound is the protection, and the parser needs no change.

**18. The wiring growths are wiring rows (SHOULD-FIX 2 of the #7744
review).** This PR adds wiring rows - `mod` declarations, `pub use`
re-exports, a command-registration field, a DeleteOperation snapshot -
to files that were already over 400 lines: commands/mod.rs 411 to 414,
commands/operation/create.rs 405 to 412, operation/mod.rs 417 to 422,
project/apply.rs 1124 to 1128, project/entity.rs 758 to 763,
post/src/post/mod.rs 815 to 816, the site guide's automate/mcp.md 685
to 686. Each growth is one to seven lines that join new code to
existing wiring; every new file stays under 400 lines. Dropped:
splitting the wiring files - the rows register logic, they are not
logic.