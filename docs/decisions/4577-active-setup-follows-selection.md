## #4577 - The active setup follows the selection, as view state

**Decided.** A click on a setup row, its radio, one of its operations or one
of its program entries makes that setup active. Activation is view state, as
a selection is: no undo step, no dirty flag (`ActivateSetup::follow`, called
by the UI door `state_active_setup`). The status line says "Setup2 is active
· Milling on Fehlmann Picomax 55" and adds "· the ribbon shows its operations"
when the machine kind changed with it; with two or more setups the work
offset chip names the active setup first ("Setup2 · G55"). The ribbon already
read the machine of the active setup (`machine::kind_of`), so it now follows
the selection.

**Why.** The setup that holds the selection is the active
one, and the view, the Heights key and the ribbon all speak of it. Before,
a click on an operation of Setup1 while Setup2 was active showed Setup1's
heights over Setup2's stock and zero.

**Kept.** The project file still saves `active_setup` (no file version
change; an older reader opens the file the same way). The command
`ActivateSetup` stays an undo step for the MCP tool `activate_setup` and the
app tests; CreateSetup, DeleteSetup and the setup order still restore the
cursor on undo.

**Against the command list.** `docs/process/code.md` lists `ActivateSetup` with
the commands. The command stays as it is for MCP; the window uses its view
form. This is a choice for the maintainer: without his word, the window goes
back to the undoable command, which is one line in `State::run`.

**Readers of the active setup on the post path.** The post
gate `setup_post_options::program_problems` compares every setup with the
active one; `posting.rs` (post_of), `posting_mounts.rs` (the fallback mount),
`posting_preview.rs`, `posting_offer.rs`, `posting_review.rs`
(`active_program`), `post_preview.rs` and `setup_post_options::of`
default to it. The gate refuses whenever two setups with operations
disagree, so which of them is active does not change whether a program
posts; only the words of the refusal name another setup. A setup without
operations that is active can still add a refusal (stricter, never looser).

**Dropped.** The Setup group caption on the ribbon ("Setup3 · Wire EDM"):
the ribbon groups have fixed titles; the chip and the status line carry it.
A view click on a toolpath move does not activate its setup yet.

**Cost to change later.** Small: the door is one function.
