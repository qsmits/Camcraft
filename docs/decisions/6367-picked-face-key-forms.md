## #6367 - The heights key keeps its card in a narrow view, and a refused pick says why

**What was decided.** Display only, after the counted review of #7984. No
height, default or path changes.

- **The card has four forms**, and the view gets the widest one that it has
  room for:
  1. each row in one line;
  2. each detail (the part of a value in parentheses) on a line of its own
     under its row;
  3. as 2, without the detail of the picked face;
  4. the rows without the picked face.

  The rule for room is not changed (`heights_key::card_rect`): the card
  stands left of the view cube and above the Display pill, with 8 px clear.
  Form 4 is the card without a pick, so a pick never takes away a card that
  has room without the pick.
- **Each refusal has a cause and what to pick instead**, for example "open
  body (no plane - pick a face of a closed body)". The data
  (`operation::face_plane`) now names an edge, a vertex, a curved face, a
  sketch and each fault of a body's winding apart. Before, the first four
  shared one refusal, and a body fault carried the advice of the alignment
  pick ("align to a closed part").

**Why.** In a 1000 px window the view is about 430 px wide. The one-line
picked-face row made the card about 317 px wide, there is room for about
295 px, and the card then was not drawn. The user lost the Clearance and Cut
values too. An open body read only "no plane", and no other page or log
carries the reason.

**Considered and dropped.**
- To put the card under the view cube, or to let it cover the cube: the
  corner furniture has one place each, and the height labels of the scene
  keep clear of both.
- To cut long texts with an ellipsis: the cut text is the reason itself.
- To accept a face of an open body as "faces up" from its winding: the
  winding of such a body is not proof of its outside (#366).

**Cost to change later.** Low: display text and layout. The refusal texts
are constants that the tests and the key read by name.
