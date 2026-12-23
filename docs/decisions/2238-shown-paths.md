## #2238 - Share the visible operation list between viewport readers

The overlay and the viewport key need the same paths in the same order. Keep the ordered entity IDs until the history, observed display inputs, selected entities or browser eyes change. The display revision includes direct writes to the active setup and operation order. The selection value also covers picks made outside the window's selection helper.

Rebuilding the list per reader cloned each operation to check its setup and suppression. A document counter alone would miss a view change. This choice retains the current visibility settings and a list of IDs, and can rebuild on unrelated history changes. Filtering the list further would require narrower change tracking. The program and its checks keep their own operation order.
