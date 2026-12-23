## #535 - A start hole is picked in a modeled opening, or typed (flow slice 52h)

**What was decided.**
1. A click in the empty space of an opening, on its wall or on its edge
   gives one start hole in that opening. An opening is a closed loop of the
   part's through silhouette, the reading that a Wire Contour of the whole
   part cuts. A blind pocket is no opening. A level face of the part keeps
   its clicked point, and a round hole keeps its centre.
2. A click in empty space hits no face, or the stock or the table behind the
   opening. The cursor's ray is read at the height of the top of each part,
   against the loops there. The loops of the top face help over a broken
   edge. A clamp that stands before the opening wins.
3. The place is the middle (the centroid of the area) when the hole fits
   there. If not, it is the point with the most room (an L, a crescent).
4. The room is half the hole's diameter plus the full kerf (the wire and a
   gap on each side) to the nearest finished wall. The kerf comes from the
   wire and the conditions of the setup, the widest one; a machine that
   states none gives 0.4 mm. A hole that does not fit is refused with both
   diameters.
5. A modeled round hole can be the start hole itself. Thus its centre needs
   no kerf round the hole: it passes when the start hole is not wider than
   the modeled hole and the modeled hole is wider than the kerf.
6. The row takes a diameter ("Hole Ø", 1 mm until changed) and a typed X and
   Y with "Add X Y", one undo step. X and Y are in the frame that the Start pick of
   a Wire Contour uses, not from the work zero.
7. While the page of the setup is open, each start hole has a diamond in the
   view, at the top of the part.
8. One law: `SetStartHoles` refuses a new hole without a tie that has too
   little room, for the page and for MCP. MCP `set_start_holes` takes the
   optional `diameter`. A hole that the setup states already is not judged
   again, and a tied hole is judged by the operation that makes it.

**Why.** Owner's walk: a click in a die opening was refused with "that face
is not flat and level", because the click hit the wall. A start hole that
cuts the finished wall makes scrap, so the command holds the law, not the
page.

**Considered and dropped.** A diameter in the store (the shape of the store
was settled in 51b; the diameter judges a new hole and is not a fact that a
post reads). The medial axis of `geo2d` for the point with the most room: it
simplifies a branch by its course and can lose the widest point. The entry
search of the path kernel: it is bound to a cutter and a keep-out. The
centre of the box as the middle: for an L it is on the inner corner.

**Not decided here.** The store and MCP call the point "part frame", while
the pick, the typed place and the Wire Contour read it as x, y of the setup.
The two agree in each setup that holds the part as modeled. For a turned
part a tied hole is read in the part frame. That difference is older than
this slice and stays.

**Cost to change later.** Low: the rules are `start_hole_room.rs` (the
default diameter and the spare kerf are constants). No file key.
