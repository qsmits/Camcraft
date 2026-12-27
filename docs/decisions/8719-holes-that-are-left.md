## #8719 - A new Drill takes the holes that are left

**Decision.** A new Drill, Bore or internal Thread that states no holes takes
the one part of the document as its source, and the size with the most holes
that no operation of the setup makes. A tie goes to the smaller size. A lathe
keeps its source of before, and so does a document with no part or with two.

A size is one diameter within 0.02 mm. A hole with a modeled thread is a size
of its own, from the record of the STEP import. A drill makes a plain hole of
its own diameter, and the tap drill of a thread. A spot, a centre drill and a
smaller pilot do not make the hole, so it stays free. A suppressed operation
makes nothing.

In the window the drill comes from the document, or else from the shipped
library when the library has one drill of that size. Of the two library rows
of a size (`DR-` and `DRJ-`) the program takes `DR-`. A tool that the user
names stays. Over MCP the caller always names the tool.

A hole whose drawn thread the drill would cut into is not proposed. The judge
is the solid check of Generate, with its rule for a tap drill under a Tap.
With a Tap on these holes, the new Drill of the window takes the tap drill and
stands before the Tap.

Detect holes on the page takes the holes that the tool of the page makes. A
spot and a centre drill take each hole. "All holes" takes each hole for each
tool. MCP `detect_holes` filters only when the caller names a `tool`.

**Why.** The next operation finishes the part. The list of before repeated
work, or put a wrong tool into a smaller hole.

**Dropped.** A list that follows a later change of the tool. It needs a record
of who gave the list, and a saved project has none.

**Cost of changing later.** Low: it changes only the start values of a new
operation and the lists of a later Detect. A saved list does not change.
