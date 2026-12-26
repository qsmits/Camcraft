## #7636 - The tool is chosen for the operation, then both are added

**Decided:** An operation button without a fitting tool opens the library; tool and operation are one undo step.

**Why:** The seeds of an operation need the tool; an operation without one would need a rule in every generator.

**Dropped:** An operation that is stored without a tool.

**To change later:** `State::use_tool_for_new`.

**The open operation page:** A new
operation leaves the open page, so the edits of that page go in first, as one
undo step of their own. While the document refuses them, no library opens, and
"Use for a new ..." adds neither the tool nor the operation. Paste goes the
same way (`op_draft::needs_the_page`).

Each other action of the library stays beside the page, as the page rule of
#6292 says: a tool that is added, copied, imported or removed is a step of its
own, and the edits wait for their own Apply. "Use for <operation>" puts the tool
on the page as one more edit. It does not apply the others first: an edit that is
refused for the old tool can be good for the new one, and the user must be able
to choose that tool.
