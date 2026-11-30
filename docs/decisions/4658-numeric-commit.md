## #4658 - Commit numeric text on Enter or focus loss

**Decided:** Use one shared helper around egui `DragValue` with
`update_while_editing(false)` for the unit lens, plain numbers, counts,
and unit-suffix fields. Keep typed text in egui's edit buffer until Enter
or focus loss. Preserve the operation page's existing Apply workflow,
which sends `EditOperationParams` and supports undo. Facing's extension
uses the same numeric path, so a temporary typed `0` cannot write its
Off sentinel while the distance is still being edited.

Keep egui's whitespace and Unicode-minus parsing behavior. Refuse invalid
and non-finite numbers with the visible message "Enter a finite number;
previous value kept." The previous numeric value stays in the draft.

**Why:** egui already owns a text edit buffer and the required commit
behavior. Delaying the draft update prevents the unit conversion and
display formatter from replacing the user's text after each key. The same
policy covers both bundle members without separate Facing logic.
Existing UI tests that intentionally committed typed values now send
Enter or lose focus before asserting the changed draft.

**Considered and dropped:** A separate text editor would duplicate egui's
focus, keyboard, and drag behavior. Per-control patches would leave other
numeric fields inconsistent. Applying document commands on each numeric
commit would change the page's established Apply workflow and undo scope.

**Cost to change later:** The commit and refusal policy is localized in
`fields_numeric.rs`. A different policy must rerun the numeric commit,
Facing extension, invalid-input, unit-lens, and existing UI command tests.

### PR #4747 review fix - commit before a draft reader

**Decided:** Commit a focused numeric editor on an outside pointer press.
Keep Apply and Place profile enabled while a numeric editor has focus,
because its buffer can differ from the draft. Keep the parser and the existing Apply command.
Queue the menu and ribbon Generate intent until the action drain, after
the properties pane renders.
The drain uses the existing generation path, including `EditOperationParams`.

**Why:** egui normally reports focus loss after the click frame. Apply can
read the old draft in that frame. Apply can also remain disabled while
the numeric buffer has a change. Keep its click target active during the
edit. An outside press commits the edit before Apply reads it. A menu or ribbon can render before the field. Its queued
Generate intent must read the draft after the field commits, including a
press and release in one frame.

**Considered and dropped:** Sending Enter in tests does not cover a direct
click. Applying each keystroke restores the original text-buffer defect.
Changing only Apply leaves earlier Generate actions with the same defect.

**Pins:** Direct Apply and Generate clicks use the typed value and retain
undo. An earlier draft reader sees the value on a direct click. An earlier
Generate action also sees the value with a press and release in one frame.
Place profile stores a directly typed translation and supports undo.
