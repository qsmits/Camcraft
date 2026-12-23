## #7910 - Offer the remaining holes of one size

**Decision.** A new hole operation starts with the diameter that covers the
most unassigned axial holes of its source in its setup. A tie goes to the
smaller diameter. Through and blind holes of the same size can share a
list. Each hole keeps its own depths. Bore takes reachable mouth rings on
stepped holes. Internal Thread needs a smaller cutter. Tap is a Drill cycle.

An unsuppressed operation other than the one being edited covers a hole
when the source and effective setup agree, the mouth centres in XY and
the entry heights agree within `BREP_HOLE_MATCH_MM` (0.02 mm), and the
diameters agree within `DIAMETER_GROUP_TOL` (0.05 mm). A drill or reamer
has to cut the full diameter. A spot and a smaller pilot leave the hole
available. A compatible tap counts at the minor or nominal size. Bore and
internal Thread count at the target diameter. This describes the work
assigned in the document. Generation and verification still judge the cut.

Quick add prefers a document drill of that size. Without one it keeps the
existing tool choice and offers a matching library drill through the usual
picker. MCP keeps a tool the caller named. Changing tools can replace a
proposal until the user picks or removes a hole. A stated list, including
an empty list or a radial list, belongs to the user. An older project
without a recorded proposal keeps its list too.

**Why.** The next operation should help finish the part. Reusing the last
tool's list repeats work. Counting every operation on the same axis would
hide work after spotting or pilot drilling and conflate a counterbore with
its through hole. Inferring ownership from equality with a fresh proposal
could erase a deliberate selection after a tool change.

**Cost of changing later.** A different ranking or tolerance changes future
proposals and the marks in the view. Existing lists remain in their
operations. Changing the meaning of the recorded origin would require a
project compatibility decision and new load, edit and undo tests.
