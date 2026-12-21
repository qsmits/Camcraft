## #7017, #7633 - A new document starts with a setup

**Decided.**

- File > New, and the document that the window opens with, have `Setup1` on the user's default machine (the default of #6570). It is the state that the document starts in: no undo step and no unsaved change. With no default machine the setup has no machine and the status line says so. No other machine takes its place.
- The buttons "Create first setup" and the row "global (no setups)" go.
- A saved project that names no setup opens as it was saved. It gets no setup and no default machine. Some posts write the name of a setup in the program, so a name would change the posted bytes. Its one stock and its one work zero act as the setup, as before.
- "New setup" in such a project gives two setups in one undo step: the first gets its name, the second is new.
- The one setup of a document cannot be deleted from the window while something of the document goes with it (its own machine, post, stock, work zero or settings); the refusal names it. The setup of an older project that only gives a name to the shared stock and work zero can go. MCP and the CLI keep their rules.

**Considered and dropped.** To give an old project its setup at the open (the materialization of `CreateSetup`). It changes no toolpath, but it changes the comments that such posts write.

**Cost to change.** `state_first_setup.rs`.
