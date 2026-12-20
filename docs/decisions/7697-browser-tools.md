## #7697 - The Browser's "Project tools" rows go; the tools window deletes a document tool

**Decided:** the Browser builds no row per tool any more. Its "Project tools" section
(`crates/ui/src/egui_app/browser_tree.rs`, the header at `:192` and the row per tool at `:205` on
`main` `ebd7ebc80`) is gone, and each setup keeps its one-line "Tools in this setup" row, which the
tester did not ask to remove. With it, the tool library window gained the one access it lacked: a
**Delete** of a document tool, with the same `CommandKind::DeleteTool` and the same `kit_prompt`
confirm the app already uses for that command. The three accesses the Browser row gave - open,
edit, delete - are the window's.

**Why the rows waited for the gate.** A click on a Browser tool row pointed the context panes at the
tool (`browser_pane.rs:315-316` -> `actions::target`, `actions.rs:337-346` and `:351`), so Properties
showed that tool's page: a read-only summary with the door "Edit in tool library"
(`tool_summary.rs:41-49`), "Edit tool shape" and `Delete` (`tool_settings.rs:58-76`). Read in the
window, the three accesses were:

1. **Open the tool's settings - already there.** A Document row's name opens the tool in the window's
   own editor (`tool_library_dialog/list.rs:291-296` sets `picked.edit`, `:266-267` calls
   `state.open_tool_in_library`), which builds the tool's draft
   (`state_tool_library_dialog.rs:247-260`). The window lists every document tool
   (`list_rows.rs:40-53` over `State::tool_names`, `state.rs:3498-3504`).
2. **Edit - already there.** The editor's Tool, Recipes and Details tabs (`mod.rs:268-362`) hold the
   rows; one Apply queues the same commands as Properties' Apply (`mod.rs:181-203`, `apply_tool`).
3. **Delete - missing, and now added.** Every delete in the window was a *component* delete
   (`components.rs:37`, `:42`, wired at `:222-231` and `:311-319`); the module named no
   `CommandKind::DeleteTool`. That command stood only in Properties (`tool_settings.rs:71-74`) and in
   the Browser's right-click tool menu (`fixture_menu.rs:134-141`), which is one of the rows this
   issue removes.
4. **Open it in Properties - not mirrored, and not needed.** No user action in the window writes
   `UiTarget::Tool` (the one write, `mod.rs:374-378`, is a guard while the shape window opens), and
   Properties' tool page is a read-only summary whose edit door points back into the window: the
   window's editor *is* the edit surface, so a door from the window to that summary would add a click
   and no access. Recorded as the one access not mirrored.

**What was added (one door, one wording).** The tool editor's footer gained `Delete`
(`tool_library_dialog/frame.rs:34-37`, the button at `:236-243`): the label is the one word the app
uses for this command, and its hover says it asks first and is one undo step. A click is
`frame::Ask::Delete`, which `act` hands to `ask_tool_delete` (`mod.rs:206`, `:214-221`); that sets
`ToolLibraryView::tool_delete_ask` (`state_tool_library_dialog.rs:185-187`) and queues nothing.
`delete_prompt::show_tool` (`delete_prompt.rs:53-90`) draws the kit decision prompt the component
delete uses: the title `Confirm delete <tool>` - the exact words `fixture_menu::decision` produced for
this command - the confirm `kit_prompt::named("Delete", [tool])` ("Delete EM-0600-4FL"), Cancel, and
Escape and the close button keeping the tool. Only `Action::Ok` queues
`CommandKind::DeleteTool(name)`, the command and the undo unit Properties' page queues; Enter answers
nothing, as every decision prompt since #6176. A tool in a table station is refused by that command
as before, and the refusal lands in the window's refusal band and the Issues card.

**How a document tool is told from a library-only one.** One predicate, `owns_tool`
(`mod.rs:222-229`): `model::find_by_name` plus `model::is_tool` - the same test the list's Document
rows make (`State::tool_names`, `state.rs:3498-3504`, which `list_rows.rs:40-53` filters by) and the
same test the Browser's old tool menu made before it offered "Delete". It is read twice: the footer's
button is dark (with its reason on hover) when the editor's name is not the document's
(`frame.rs:237`), and `show_tool` re-reads it before drawing, dropping the question when the tool
left by another door, by undo or by a rename (`delete_prompt.rs:62-67`). So a catalog entry, a "My
library" component and a name that is gone are never offered a delete and never queue one - and no
kernel change was needed: `DeleteTool` already refuses an unknown name (`tool_delete.rs:93-104`).

**Why the delete lives in the window, not in a second Browser door.** The tester's request is that
the tools live in the tools window only, so a second Browser delete would rebuild the row the issue
removes. One door also keeps one wording and one confirm for one command. The Browser keeps what it
already had for reaching that window: the ribbon's Tools cell (`panes/run.rs:29`) and the View menu's
"Tool library…" (`browser_pane.rs:185-188`), plus each setup's "Tools in this setup" row and its
page, which opens a tool in Properties in one click (`tool_list_page.rs:225-227`).

**The right-click tool menu.** Removing the rows removed its only target: a tool row was the only
producer of `Leaf::Tool` and so of `TreeMenuTarget::Tool`. Rather than leave a menu that opens on
nothing, that target and the `Leaf` variant are gone (`browser_menu.rs`, `fixture_menu.rs`,
`state.rs`); a leaf that no longer stands returns an empty menu, which is how the surrounding code
handles every menu whose subject is gone. The keyboard law that the tool's Delete carried - Enter on
a fresh menu never answers a decision - is now pinned on the fixture row's "Stop using as fixture".

**What was considered and dropped:** (a) the issue's smaller step, one "Project tools" row with the
count that opens the tools window: with the window's delete in place it would keep a door to the
window, but it keeps a section and a count for something the tester wants in the window only, so the
rows went instead; (b) a "Show in Properties" button in the window's editor (see 4 above); (c) a
delete on the tool *list* row rather than in the editor: the editor is where the other verbs of that
tool (Apply, Cancel, Duplicate) already stand, and the list stays a picker.

**Tests.** Added `tests::tool_library_delete_tool` (8: one click asks and deletes nothing; Cancel;
the named confirm deletes in one undo step; Enter; Escape; the kit order; a name the document does
not own; the operation that used it says "blocked" until undo) and `tests::browser_tool_rows` (2: a
fifteen-tool project builds no Browser row per tool and no `tool:` kit key, with the setup's one-line
row still counting what it uses; the View menu opens the window, which opens, edits and deletes the
same tool). Changed, not deleted: `tests::browser_kit_menus`'s four tool-menu tests moved onto the
fixture decision and into the new file, and `tests::browser_delete`'s three tool tests moved into the
new file's window door. Updated expectations: `setup_tree.rs` (no "(no tools yet)" row, two sections,
the one-line row's tooltip), `page_layout.rs`, `structural.rs`, `model_groups.rs`, and five tests
that clicked the tool row now point the context panes at the tool by name
(`tool_numbers_door`, `tool_numbers_door_shots`, `tool_properties`, `tool_holder_reference`,
`waterjet_recipe`). No test was dropped; the crate's `#[test]` count rose.

**Still not mirrored:** a door from the window to the tool's Properties summary (item 4), by choice;
and the Browser no longer tells a tool's outline diameter and kind on a row, because there is no row
- the window's list has the Ø, Type, Flute and Holder columns instead.

**Cost to change:** the rows are one block in `browser_tree.rs` plus the `Leaf::Tool`,
`TreeMenuTarget::Tool` and `BrowserSection::Tools` variants, all now deleted; bringing a tool row
back would rebuild them. The window's delete is one footer button, one `Ask`, one state field and one
prompt, so removing it leaves `DeleteTool` where it was before: Properties only.
