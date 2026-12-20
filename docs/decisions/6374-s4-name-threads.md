## #6374 - Detect holes names modeled threads, `detect_threads` (slice S4)

**What was decided.** Detect holes (`detect_holes` with a model) names the
modeled threads of the model. Each hole that holds a thread carries
`modeled_thread` (id, label, state, cause, `replaced: false`, a note). The
answer has a `threads` list, `threads_checked` (`complete`, `not_checked`,
`not_applicable`) and a reason when the model is not checked. `detect_threads`
(MCP) scans the STEP text of a model again and lands the record as one undo
step. Nothing is replaced and no facet changes.

1. **Owner decision: option (a).** The hole stays in its group with its
   suggestion. Nothing is dropped. Recorded by the owner on the issue as
   "Owner decision (S4)". A tap or a thread mill must stay possible on every
   hole that carries a modeled thread: nothing in S4 refuses one.
2. **The match is by axis.** The thread axis is moved into the frame of the
   hole list with `setup_align::pose_in` (the pose that `material_of` uses).
   A hole holds a thread when the axis is within 0.1 mm of the hole centre and
   the extents along Z overlap. A leaning axis matches no axial hole. A thread
   with no hole on its axis is listed with an empty `holes` list and a note.
   Pins: the `thread_holes` unit tests and `the_plate_names_its_two_threads_on_the_holes_that_hold_them`.
3. **A model that is not checked never reads as "no threads".** A STEP model
   with no record, or a scan that did not finish, answers `not_checked` with
   the reason; a model with no STEP text answers `not_applicable`.
4. **`detect_threads` stands on the same facets.** It parses the STEP text at
   the facet budget of the model and lands the record only when the facets of
   that read equal the facets of the model. A repaired or changed model is
   refused by name. A STEP file with no length unit, imported with a units
   setting, is refused too (the tool has no units argument).
5. **What the hole reads as today.** On the plate the hole on each M8 thread
   axis is in the `through` group (diameter 6.7795 = the thread minor), not in
   a tapped group. S4 does not change this. The group word changes when a later
   slice (S8) lets the callout drive the hole type.

6. **No hole is named on a record that may be stale.** When other facets
   landed since the scan (`ranges_valid` is false), the zones (axis, radii,
   extent) may be wrong too: a plain bore that is left after a repair could
   be named a modeled thread. So `detect_holes` tags no hole then. It answers
   `threads_checked: not_checked` with the reason "the model changed since
   the scan; run detect_threads, and if it refuses, import the file again", the
   same words as the operation notes. The step is named for both cases because
   the readout does not read the STEP text again to tell them apart: when the
   facets of the update equal the facets of the text, `detect_threads` lands a
   new record and the names come back; when the facets differ (a repair, a
   changed mesh), it refuses and says "import the file again". Pins: the
   sequence tests of `commands_undo::model_threads::detect_threads`.
   `list_threads` still lists the finds, each `not_replaceable` with the
   cause "model changed since detection". Undo of the update brings the
   names back. Pins: `holes_name_no_thread_when_the_facet_ranges_are_void`,
   `a_model_update_that_changes_the_facets_names_no_hole_and_list_threads_says_not_replaceable`
   (with the undo) and
   `a_model_whose_holes_moved_after_the_scan_names_no_hole_and_its_operations_say_not_checked`.
7. **The check output names the modeled thread too** (owner decision, second
   paragraph). The `generate` and `verify` rows of an operation whose holes hold
   an unreplaced modeled thread get a `modeled_thread_notes` field: the hole, the
   thread and the note "this hole holds modeled thread M8x1.25, not replaced
   yet". The note states one fact about the hole. It gives no cause for any
   finding, because the same note stands on a clean row, on a row with a fixture
   hit and on a row with a real gouge. No status, count, blocking flag, held-by
   list or finding changes. The row and its notes are made together, from one
   read of the world, also in the background generate. A model with no record,
   or a record that is not current, gives one note that says threads are not
   checked and names no hole. A model that moved or turned, so that the thread is
   no longer under the stored hole, gives no note. Pins:
   `the_thread_note_changes_nothing_but_itself` (the same scene with the record
   cleared gives the same answers, notes removed; the post is still refused),
   `generate_and_verify_name_the_modeled_thread_and_change_no_verdict` (it also posts: the post is refused and names the gouge),
   `a_moved_or_turned_model_names_no_thread_and_a_model_put_back_does`,
   `an_operation_of_a_second_setup_is_named_and_a_model_goes_when_its_last_reference_goes`,
   `an_operation_of_a_model_with_no_record_says_threads_not_checked_and_names_no_hole`.
   A setup that has its own alignment is read with the same pose code as the
   hole list (`setup_align::pose_in`); only the unit test with a hand-made
   rotation pins that frame.
8. **An incomplete scan is never ready.** A scan that did not run to its end
   (for example a second solid over the face budget) keeps the finds of the
   solids that were read. In `list_threads` and `detect_threads` each of those
   rows is `not_replaceable` and `replaceable` is false. The cause of the find
   itself comes first ("cut by another feature"); else it is "threads not
   checked: ...". The hole tags and the operation notes say "threads not
   checked" and name no hole. One function, `ModeledThread::state_cause`,
   gives the state and the cause. The pin uses a hand-made record (the repo
   has no STEP with a solid over the budget):
   `an_incomplete_scan_shows_no_ready_or_replaceable_row_anywhere`, which also
   checks the operation note.
9. **Cost.** The notes of one `generate` or `verify` answer project the threads
   of each (model, setup) pair once, not once for each operation.
   A rigid tap on a modeled thread is not exercised in this slice.

**Why.** The tap-drill pairing and the gouge check both read the modeled
thread as a hole today and nothing names it. A name on the hole row lets a
reader see why, before the replace slices change the geometry.

**Dropped.** Option (b), taking the thread position out of the hole groups
(it would remove the drill and tap suggestion before a replace exists), and
option (c), a hole marked "unverified" and kept out of `create`.

**Cost to change.** The answer fields are additive. The command is one small
file; the match is one file.

10. **Only axial holes are named.** The `cross` list of a Drill operation (radial
   holes) is not matched: the match reads upright axes along Z, and no radial
   fixture exists to pin a sloped axis or the sign of the cross-hole travel.
   Dropped: a guessed radial match. The `generate` and `verify` descriptions and
   the tool reference say "axial".

**Not exercised here.** A setup alignment that turns the part (a translation is pinned by
`a_setup_alignment_that_moves_the_part_still_names_the_threads_on_their_holes`; a hand-made rotation by the unit tests). A
mesh-only model has no thread record.
