## #6099 - Pick a closed outline by its wall

A plain Faces click on a vertical wall of a planar outline operation
follows the bottom edge through the part's feature graph in setup
coordinates. A fork, a gap or a ring with no area stops the pick. The
message offers a horizontal face. A bridge across a gap could cut the
wrong side of the part.

Store the bottom rim as ordinary chain picks. Show the faces along it as
highlights only. Storing those faces as well would feed upright faces
back into the planar boundary calculation. Use the existing selection
height references so the rim follows a moved part. Top is the rim plus
the clicked wall's height. For Contour and planar Trace, Bottom is the
rim itself. For Chamfer the tool angle and requested width still set the
cut depth.

The geometry command checks the proposed heights and saves the levels
and picks together for Undo. Changing the click rule later would affect
future picks only. A persistent association with the top edge after a
change in wall height would need another stored reference.
