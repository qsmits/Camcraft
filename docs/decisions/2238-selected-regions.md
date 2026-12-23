## #2238 - Share the selected operations between region readers

Read live picks directly and sort by name to preserve the earlier order of draws. Keep the selection itself in pick order for commands. Keep the selected operations for the same history revision, display revision and selection. A history revision alone misses a direct operation write or a change of picks. A window counter alone misses selection changes made through the session API.

The list retains one copy of each selected operation until an input changes. This avoids visiting every named entity and copying selected hole lists for each overlay reader. The tests cover deletion and name reuse, selection order, a history reset, a direct operation write, a pick change and reuse between reads. Generation and program order stay independent of this list.
