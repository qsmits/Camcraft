## #6570 - Use the default machine for a new setup

**Decided.** The app's normal setup creation uses the machine marked
**Set as default** in the Machines Library if the setup has no inherited
machine and contains no operations. **Create first setup** mounts it on
the document when the document is empty of operations. When the implicit
setup already contains operations, including failed or suppressed operations,
it keeps the document's machine and post. If a default is set and the document
has no machine, the status line and a note in Issues explain why setup
creation skipped the default. **New setup** in a document with setups
mounts it on the new setup only. A datum transfer keeps the source setup's
machine and post, including an empty mount.

**Why.** Setup creation uses the catalogue assignment checks and the
same rules for the machine's named post. A post the user chose keeps
precedence. If the machine is missing or the assignment fails, the app
creates the setup and records one Issues row. For example, a missing default
shows `Setup1 has no machine: the default 'shop-mill.mch' is not in the library.`
Other failures show `Setup1 has no machine: the default '<name>' was refused: <reason>`.
Each refusal or note belongs to its setup in the current document. It stays
visible through other status messages and has one **Dismiss** action. It
goes when the setup gets its own machine or inherits one, when deletion or
undo removes the setup, or when another document replaces the current one.
Redo restores the setup without repeating the old notice. As with manual
assignment, a registered post can be selected when its script is missing
from disk. Posting refuses the missing script.

Undo removes the creation and its mount in one step. The project saves
the machine definition, so reopening and redo use the same machine even
after a default change or on a different computer.

**Dropped.** Applying the preference to open, import, datum transfer,
guided setup or automation would make those results depend on a local
setting. MCP, CLI and script creation keep their existing behavior.
Applying the default to a first setup with operations could change
their effective machine and NC output.
Applying the default post preference is a separate decision.
Keeping setup notices until Dismiss would leave incorrect rows after the
setup acquired a machine or the project closed. The Issues list checks the
stored setup identities against the open document when its version changes
or a new notice is added.

**Cost to change.** A change to the default policy would need to preserve
the machine and post stored in existing projects. The choice is made on
creation, and the project format needs no new preference field.
