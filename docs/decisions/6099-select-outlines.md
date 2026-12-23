## #6099 - Select closed outlines at one level

In Faces and Edges, Select all on a planar Contour, Trace or Chamfer
takes closed rims from visible parts. Compare their heights in setup
coordinates with the operation's cut level. Use Bottom for Contour and
planar Trace, and Top for Chamfer. For each body take the nearest rim
level. With Side Outside, consider outer rims only. All edges offers the
closed rims across levels. Tell the user which choice ran and how many
outlines it found.

Build each rim from the face boundary and its pickable edge runs. A run
that continues beyond the rim can contribute individual segments. Leave
out rims with a gap, missing edges or no enclosed area. Selecting every
visible edge would also pick the upright edges and seams of a solid.
The ordinary geometry command still owns validation and undo.

The choice changes which existing edge ids a new click submits. A
different level preference later would change that click and its tests.
It would require no conversion of saved operations.
