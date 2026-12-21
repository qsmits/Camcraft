## #6442 - A refusal that names its field gets one row action

**What was decided.**

- A generation refusal can name the field of the operation page that the user corrects. The key is the row's label. It rides `GenError::Field`, `CommandError::MachiningField` and the stored `GenFailure::field`. The project file keeps it as the optional `field` key of the failure record (`FailureDto`). A record without a field writes no key.
- The first refusal that names a field is the undecided Side of a 2D Chamfer on picked rings (`contour_auto_pick.rs`, #6382). Its message is unchanged. A mixed pick (the picked edges need different sides) names no field: one Side cannot serve both, so the user splits the pick into operations. Other refusals name no field yet.
- A key is kept only when it is 1 to 64 bytes (`project::field_ok`, `FIELD_MAX`). The record command and the loader use this one check, so a saved record always opens again. The command drops a key that fails the check and still records the refusal. `GenFailure::field` is an `Arc<str>`, so a clone of the record does not allocate for the key.
- The Issues row of a failed operation shows `Show field` (`Fix::Correct`) when its record names a field that the page of its kind draws (`refusal_field::target`, the same lookup that the click uses). Otherwise it keeps `Regenerate`, also for a loaded key that no row of that kind has. A stale path keeps `Regenerate`.
- The action shows the Properties pane (`LayoutRequest::Show`, which also unfolds a folded pane), selects and opens the operation and, when the record holds a spot (`GenFailure::at`), moves the camera to it with `actions::frame_at`. The field part waits up to 10 frames for the operation page of that operation (`refusal_field::pump`, called by `op_page::operation_page`). That page opens the group of the field (also a group that the user folded) and files a field-find request (#6443): a row drawn by `searched_row` (`prop_row`, `prop_row_hint`) scrolls into view, and a number field also takes the focus. The Side row is a combo: it scrolls into view and takes no focus. A check row (`check_row`, `check_row_with`) does not take the request; no current key names one. It writes no value.
- The button's tooltip is built only while the pointer is on it (`on_hover_ui`), so a still frame formats no tooltip text.
- The table that maps a key to a row and a section is `issues_card/refusal_field.rs`. The table lists Side for the 2D Chamfer and for the Contour, whose pages draw that row on Geometry. A key whose kind has no entry opens the operation only.

**Undo.** The action is not an undo step. It selects the operation, and selection is the ephemeral `Select` command that is not on the undo timeline (`History::execute_ephemeral`). The camera move, the scroll and the focus are view state. The user's correction is an ordinary edit command and is undoable. The test `show_field_opens_the_operation_at_the_side_row_and_writes_nothing` checks that the history length does not change.

**Why.** The refusal already says what is wrong. The user then needs the field. A message cannot carry the field safely in text, so the key is a typed value. A new variant keeps every existing refusal as it was: the text and the matches that read the text do not change.

**Dropped.**

- `Show field` on every failed row (an operation without a key would open its page only). It would remove `Regenerate` for failures that need no correction.
- Adding the Side row to the command search table of #6443: the search would list a row that the user did not ask for. The refusal table is separate.
- A field key inside the message text. A reader of the text would have to parse it.

**Cost to change.** A new key needs one line in `FIELDS` of `refusal_field.rs` and the generator site that raises `GenError::invalid_field`. A key that no page row has opens the operation only. The `field` key of the project file is optional and ignored by older readers.

**Left open.** The refusal dialog of the post (`post_refusal.rs`) is not changed: its refusals are post refusals, not generation refusals. Each other deterministic generation refusal needs its own key (one issue each).
