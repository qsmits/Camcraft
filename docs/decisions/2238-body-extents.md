## #2238 - Keep both viewport bounds for a turned part

The grid needs the bounds in the active setup while the triad needs the bounds in document coordinates. A single pose per mesh made the two readers evict each other's bounds every frame. Keep the two most recent poses per live mesh, using the existing weak facet reference, length and pose bits.

Computing one union for the two views would move the grid or change the length of the triad. Keeping every pose would grow with each move. The second entry costs one extra pose and its bounds per live mesh, and a third pose needs a new walk. These bounds are for display only.
