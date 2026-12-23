## #2238 - Keep the Drill preview and its triangles with their inputs

A Drill on one model, with the default area controls and no tilt, can project its silhouette and hole rims from an immutable snapshot. The snapshot keeps the local facet allocation, pose, axial holes and whether any cross hole is present. Use the same region calculation as generation. The display reads the height separately so the plane follows a height edit without another projection. Other kinds and other sources keep their existing region rules.

Keep a triangulation with its region for the lifetime of that region's fill ID. Building triangles on every frame cost as much as an entire frame on the interface plate. A generation stamp by itself would also discard the silhouette after a feed edit.

While a changed hole list is being projected, keep the model and previous path visible and omit the inaccurate fill. Only a result for the current inputs may supply the next outline and fill. The cost is storage for pending geometry and the retained triangles. Extending this to other operations would require capturing their area, selection and plane inputs too. Generation, checking and posting keep their own reads.
