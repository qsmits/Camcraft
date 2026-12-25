## #7637 - Draw the cutter and holder saved in My tools

Give the side view and its drawing cache the saved cutter outline and
holder body from the selected library entry. Keep the geometry of shipped
and document tools separate.

We ruled out rebuilding the profile from nominal dimensions or looking up
a document tool by name. Neither can reproduce a custom shape in a fresh
document. A later change would need to update the drawing inputs and the
cache together and check each source again.
