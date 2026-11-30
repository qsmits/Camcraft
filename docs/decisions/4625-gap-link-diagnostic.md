## #4625 - Explain refused straight gap links

The finishing raster now records one aggregated note when a requested
`Straight` gap link fails its existing swept-ball certification. Each raster
pass gets one note. The note names
the support facet, its padded XY region, and the measured intrusion of the
worst refusal. The existing hop remains the fallback.

This keeps certification, geometry, and movement unchanged. The diagnostic is
path metadata only, so it is not posted as machine motion. A non-finite or
otherwise unidentifiable refusal remains a refusal without a fabricated facet
or intrusion value.

Considered and dropped: changing the clearance test, choosing a different
link, or emitting one note per refusal. Those options could change movement or
make the status output noisy.

Changing this later requires preserving the boolean certification law and the
plain-hop byte sequence while updating the motion regression pin.
