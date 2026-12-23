## #7636 - The tool is chosen for the operation, then both are added

**Decided:** An operation button without a fitting tool opens the library; tool and operation are one undo step.

**Why:** The seeds of an operation need the tool; an operation without one would need a rule in every generator.

**Dropped:** An operation that is stored without a tool.

**To change later:** `State::use_tool_for_new`.
