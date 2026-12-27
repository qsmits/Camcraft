## #339 - Match the fixtures seen in each window (S14 and S15)

Use the original library entry when editing or removing a fixture. For a
batch replacement, retain every conflicting entry. Check them all again
under the library lock and refuse the whole batch if one has changed,
appeared or gone. Save checks again and asks about the new list. The
editor keeps a refused draft until the user chooses to discard it.

A name and a facet count cannot identify a shape or its datum. A change
to another fixture need not block an edit. Holding the mesh behind a
shared pointer keeps it available for comparison and placement without
copying its facets on each draw. Merging individual fields later would
need a way to show the combined geometry before writing it.
