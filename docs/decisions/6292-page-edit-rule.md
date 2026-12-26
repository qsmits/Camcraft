## Flow slice 19 - the edits of an operation page

**Decided.** The operation page shows a draft of its operation, and no way out
of the page drops an edit without a word (flow design v1 2.6, v2 10.1, D9, D34).

- The draft holds every control of the page: the parameters, the boundary, the
  tool, the source, the coolant and the operation's own spindle speed. A new
  tool brings its own feeds into the draft, as `EditOperationLinks` seeds them.
- Apply, Generate (page, ribbon, row menu, Ctrl+G, Issues), Simulate, Post,
  Regenerate, Save, Copy, New, Open, Quit, another document tab, Close and a
  click on another row apply the edits first, as one undo step
  (`EditOperationPage`), and one status line says "Rough: 2 edits applied".
- The rule stands at the two places that every caller passes: `State::run`
  (each command that reads the document or leaves it) and the draft's reload
  (`sync_ops_ui`, a page that the user left). So a keyboard shortcut, an Issues
  button, the Post window and an agent over MCP meet it too.
- When the document changes under the draft (an agent, an undo, another
  operation's toolpath), the edits stay and every other field takes the new
  value: a three-way merge by the names of the project file. A value with parts
  that belong together (a height, a lead) is one field.
- An edit that the document refuses keeps the user on the page: the run does not
  start, the field is marked, the queue of the click that left is dropped.
- A number that is still typed in its field is not in the draft. A command that
  reads the document waits one frame while the field gives its number to the
  draft; an agent's call waits the same way. Ctrl+S, Ctrl+P, Ctrl+G, New, Open
  and Quit fire while a number is typed on the page, and end the field first.
- A click that is no press of the mouse (a screen reader), and a press with its
  release in one frame, wait at the entry of the frame until the field of the
  page has ended (`fields_typed_first.rs`). No button has to ask for it. A
  command from outside waits in the queue, whatever it is; the four that leave
  the caret are named there (`leaves_the_caret`).
- After its page was left, the draft stays as a mirror of its operation, for the
  view, and follows the document. It is not the open page then: a click, a tool
  or a list that means the open page asks `open_operation`, never the name in
  the draft alone.
- Esc (D34): a field that is typed takes it back; then Esc drops the edits and
  stays; then Esc closes the page. The footer line says what the next Esc does:
  "3 edits not applied - Esc discards them", "Esc closes". Undo takes a discard
  back while nothing came after it. "Discard edits" is in the page's menu.
- Main's rules stay under the page (24 Dec, with the merge of main): the page
  edit writes the turn-review note of the hole places as the parameter door
  does (#8412, `Review`), and a check that is refused or only previewed puts the
  note back with the operation. A window of the key-owner list (#8476) owns Esc
  as it owns the scene keys: Esc over it never drops the edits of the page.
  The two deletes of the GUI (#5860) keep their refusal of a used model and
  carry the pending edits of a deleted page, as before.
- The footer is Close, Apply, Generate on every page (D4); Rename, Clear
  toolpath, Discard edits and Delete are in the page's menu.

**Considered and dropped.**
- A merge field by field of the domain structs: it needs a line for each new
  field. The project file's names give it for free.
- Picks in the view as edits of the draft: a pick is a click in the view, it
  stays its own undo step, and the draft takes it in as any change of the
  document.
- A dialog that asks on leave: the design takes D9 (apply).
- A hold in each button that reads the draft: a new button would miss it, as
  Close, Apply and Generate did.
- The typed number in the draft at each key: "12" would pass through 1, with the
  clamp and the linked fields of 1, and a number is applied at the end of the
  typing (#4658).

**Cost to change.** `op_draft*.rs`, `EditOperationPage`.
