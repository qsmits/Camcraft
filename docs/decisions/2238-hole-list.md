## #2238 - Draw only the visible rows of a long hole list

Keep the hole list in the operation page's scroll area. Skip offscreen rows and reserve their height so the rest of the form stays in place. The number on a Remove button remains the position in the full list.

Formatting every hole on a pointer move costs work even when the groups above the list fill the window. A separate scroll area would add another control for moving through the page.

This ties the skipped height to the row layout. A change to the coordinate lines, button height or spacing must also account for the scroll extent. The stored hole order, undo and generation stay unchanged.
