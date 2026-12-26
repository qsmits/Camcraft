## #8984 - Each row of the operation list shows its own name, and a file with two rows of one name opens

**What was decided:** a row of the operation list is an operation, a pattern folder or a Pause / Home entry. It shows its label, or its key when it has no label. No two rows show one name, and no label is the key of another row. The rule is in `crates/app/src/row_names.rs`: each door that makes a row reads `is_free`, and a rename reads `is_taken`. A project file that breaks the rule opens. The load drops the label that conflicts, the row shows its key, and a note names the row and the name that it lost.

**Why:** the app could save a project that it then refused to open, and a call by name reached the first of two rows. The order of the coordinator (coor seq 174759) asks to close the class for new, rename, copy, paste, import and undo.

**Choices inside that:**
- The rule is a door for rows, not a part of `model::name_is_free`. That function is also the door for tools, models, setups, stock and fixtures. With the rule there, an operation with the label `Stock` could stop the user from setting the stock.
- The Pause and Home entries are in the rule. They are rows of the same list, and the reorder tool finds them by the same names. A rename to the key of an entry is now refused.
- The load drops the label and does not make a new one (`Face2 (2)`). A key is always free, so one pass is enough, and the note gives the lost name. For two equal labels, the first row in the file keeps it.
- The load also repairs a conflict with a folder label. Such a file opened before with no message.
- Undo and redo need no check. The history is linear, so an undo restores a name into the document that had it. A test pins it.

**Considered and dropped:**
- A check at the save. No door can make the conflict now, and a refused save can lose work.
- A lookup that refuses a name of two rows. No document in the app can have two such rows now.

**Not changed:** a tool, a model or a setup can have the name that an operation shows.

**Cost to change later:** one function for the doors and one for the load (`crates/app/src/project/row_labels.rs`). The file format does not change.
