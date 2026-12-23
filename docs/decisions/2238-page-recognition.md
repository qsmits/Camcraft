## #2238 - Preserve the geometry of the Drill draft when capturing its places

For a Drill page with a model source, keep the local facets, their pose in the operation's setup, and the face table together. Recognition can run outside the window thread on that snapshot. The page uses its own result when following a turn, even if an edit has since moved the model or replaced the mesh or its face table.

Reading the live part at the next turn loses the original hole identities. Computing all the places each time a draft opens or refreshes makes the window wait for every facet. Keeping a snapshot retains references to the original geometry while the draft needs it. Sharing results across pages later would require comparing all three inputs. Generating operations, reviewing changed lists and posting still use their existing paths.
