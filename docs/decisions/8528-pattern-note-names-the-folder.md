## #8528 - The note on a turned pattern folder names the folder

**Decided.** The review note that holds the post after a turn of the part gives the label of the pattern folder: "... the direction of its pattern folder 'Bolt row' was stated ...". A folder with no label of its own is named as the operation list shows it (`Pattern1`). The post, the operation page, MCP and the script read the same note.

**Why.** The hold came with #8412 (`8412-places-follow-the-part.md`, the row on pattern directions). Its note gave the label of the operation only. The user corrects the direction in the folder, not in the operation, and a setup can have more than one folder.

**Dropped.**
- One line for each folder in place of one for each member: **Mark reviewed** is on the operation, so the note stays where the user answers it.
- A stored text: the note is made when it is read, so a new label shows at once, and a file holds no old one.

**Cost to change later.** Small: one text and its tests.
