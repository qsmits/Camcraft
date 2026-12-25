## #7637 - My tools is one .camtools file

**Decided:** The user's tools live in one file in the user folder, in the format of the tool export.

**Why:** It carries the holder and the stack, and the user can copy it.

**Dropped:** One file for each tool; stars inside the file.

**To change later:** The store is `app::my_tools`.

**The mark of an own tool:** a list row of an own tool says "My tools" behind
its name, because a shipped tool can have the same name and the
same sizes. Dropped: the State column. Its words "in project" and "in use" go
by the name, so they stand on both rows.

**Two jobs, one component id:** a component id is unique in one document only.
A part whose id stands for a different part in the file, or in the document
that takes the tool, gets a number ("arbor-1 (2)") in its row and in the stack
that names it. An equal part is shared, and a tool that goes back to its job
finds its own row again. Each save reads its own text back and compares each
tool whole before it writes. Dropped: a refusal by the id, because a user with
two jobs cannot rename a part of a job that is finished. The import of a
library file keeps its refusal by the id.

**Add to document for an own tool:** as for a shipped one. The speed is held to
the spindle of the machine, and a tool without a holder takes the default one.
A stored holder stays, and so does each speed that the spindle reaches. The
speed does not move to the row of the document's material, as for the import of
a library file; a shipped tool has no such rows. A name that the document has for a different tool gets a number; the same tool is
not added twice.

**Known limit:** two windows that save at the same moment: the last one wins
(#8705).
