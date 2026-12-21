## #6442 - The button of an issue lands on the field and marks it

**Decided.**

- `issues_card/refusal_field.rs` has one table: a field key and the kinds whose page has the row. The Issues row takes its button from it, and the click finds the row with it. The test `every_field_of_the_table_is_a_row_of_its_page` draws each kind and each key, so the table cannot name a row that a page does not have.
- New keys: the tool, "Clearance Z", "Retract Z", "Bottom Z" and "Stepdown". The generators of the 2D kinds name the height that they refuse (`GenError::invalid_field`). Their texts do not change.
- The pages title one height in different words ("Clearance Z", "Clearance (beam off)", "Clearance"). A height row answers by the end of its tag (`heights_page::height_field`), not by its title.
- The mark (`layout/field_mark.rs`) is the kit's flagged outline and its attention dot, in the kit's tokens. It is one slot of view state: no command, not saved. It goes when the document changes or the page of another operation draws.
- The cause is saved with the operation by the parts that exist: the findings in the toolpath cache, the refusal in `GenFailure`. The project format does not change.

**Dropped.** A mark that stays until the cause is gone: after an edit the path is stale, and nobody knows yet if the edit was the right one.

**Kit gap.** `checked_field` draws the outline only round its own text field. A combo or a tool picker needs the same outline as a public helper (#6159).

**Cost to change.** A new key needs one line in `find`, the generator site that names it, and a row that answers.
