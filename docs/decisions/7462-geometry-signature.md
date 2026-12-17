## #7462 - Invalidate the geometry signature when facets change

Clear the cached geometry signature in `model::set_facets`. Clear it also
when undoing a model update removes the facet component. Keep the existing
stock invalidation and keep revision and signature values as they are today.

Undo restores a previous revision number. A subsequent edit can reuse the
number of the undone geometry, so a revision match alone cannot establish
that the cached signature describes the current facets. Clearing the memo at
the write makes the next read use the current facets. An update with the
same geometry still produces the same signature and keeps its path current.

We considered a monotonic revision counter. That would change how undo, redo,
and project load restore revisions. Replacing revision restoration would
require a review of those callers and of saved records that use revisions.
