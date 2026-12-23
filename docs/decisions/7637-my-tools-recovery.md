## #7637 - Readable tools in a damaged library (S16)

Use the same checks for each definition in the list and in the importer.
Only the list can show a partial result. It explains how to copy a readable
tool to the document. Hide both copies of a repeated name because picking
either could load the wrong tool. Keep the shared header and component
table strict. Never write the partial result back, as that would lose
unreadable entries. Repair in place would need a lossless editor for them.
