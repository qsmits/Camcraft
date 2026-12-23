## #2238 - Reuse a mesh index for viewport picks

Keep the spatial index in the part's local coordinates, keyed by its immutable facet allocation. Each ray uses the live pose. A mesh replacement gets a new index even if the facet count is unchanged.

A pointer move can ask for a front face and several lines of sight to candidate edges. The index removes distant triangles from those searches. The existing ray test still decides each hit, with the original facet order breaking distance ties. Caching a screen position would save work only when the pointer stayed still.

The cost is one index build per new mesh and storage for the bounds and facet indices. Changing the index later requires matching the linear pick and preserving visibility at edges and corners.
