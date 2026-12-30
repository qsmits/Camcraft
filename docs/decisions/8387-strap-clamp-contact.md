## #8387 - a strap clamp that does not press on the stock is named

This entry is for point 4 of the issue only.

**What was decided.**

1. The seat check reads the clamped face (the underside of the strap, from the
   toe to the heel block) against the material under it. The highest point of
   the stock there is the contact. Less than 0.02 mm is a touch, and a touch is
   quiet. This is the same limit as for each other seat.
2. Air under the strap holds the post when nothing else is shown to hold the
   stock. It is a warning when a vise, a chuck or a mod vise has the stock,
   when a different strap clamp presses on it, or when an imported fixture is
   at it. A vise, a chuck or a mod vise that lost the stock does not count, also
   when it has its own hold. A fixture that the strap presses on in place of the
   stock, and that is not packing (point 11), does not hold the stock, so it does
   not make the hold a warning. The hold and the warning name that fixture. The
   text of the hold says to take it away first: it keeps the strap up.
3. Stock in the strap holds the post in each case, with the depth. For a stock
   that no operation cut, the hold of before stays, and the depth is added to
   its line.
4. A clamp with no stock under its strap is a warning with the distance. It is
   a note when a vise, a chuck or a mod vise has the stock. It is quiet when it
   presses on a fixture and something else holds the stock: it can be there for
   that fixture. "Something else" is the same as in point 2. When nothing else
   holds the stock, the warning stays and names that fixture: a step block can
   be the support of the strap only. It stays a warning and not a hold. The
   document does not know what a clamp beside the stock is for, and a setup with
   no fixture at all is not held either.
5. A tilted clamp, and a stock that is read to a grid cell only and leaves the
   answer open, are warnings. Air under the strap at the edge of such a stock
   is not open: with air or with no stock there, the strap does not press. The
   same is true for a strap less than one cell beside such a stock: with a touch
   or with stock in the strap one cell nearer, the answer is open; with air there,
   the strap is beside the stock. This does not change with the width of the
   strap. A stock that is not known names the clamp as it names a vise.
6. A clamp that is drawn with another shape than its sizes make is a warning.
   An old project can keep the sizes beside an import over the clamp (#9682),
   and the sizes say nothing of that shape. Such a clamp does not count as one
   that presses.
7. A clamp excuses a lost vise or a lost chuck only when its strap presses on the
   stock. Its heel block at the stock, or air under its strap, excuses nothing.
   A clamp that is not read (tilted, another shape, a stock from the grid) does
   not hold the post, but the lost fixture stays a warning. A vise that is spare
   at a stock that is taken over needs a clamp that is read and presses.
8. "It presses on a fixture" needs a fixture that ends at the strap and does not
   go through it. A different strap clamp is no such fixture: two loose clamps
   would excuse each other.
9. On a stock that was cut, the edge of the strap is read each 0.25 mm. The
   grid alone misses a wall that is less than half a cell in the strap.
10. No command seats a clamp again. The text gives the clamp height that
   touches.
11. Packing between the strap and the stock is usual practice, and the clamp
   holds the stock through it. A fixture is packing when, on at least one line
   under the strap, one unbroken piece of it goes from the top of the stock to
   the underside of the strap, each end within 0.02 mm. A touch of the stock
   that is not under the strap does not count, and none of the fixture can be
   in the stock under the strap. On a stock that is read to a grid cell, the
   top of the stock must also be there one cell to each side. Each fixture under
   the strap is read, not only the first.
12. A clamp on packing is a warning that names the packing and says to check
   that it cannot move. It is not quiet: the document does not know if the pad
   is fixed. No text says to take right packing away.
13. One clamp on packing holds the stock as one clamp that touches it does. Thus
   a second clamp with air under its strap is a warning beside it, and the post
   goes on with both warnings. With no clamp that touches and none on packing,
   each loose clamp stays a hold.
14. A clamp on packing does not excuse a lost vise or a lost chuck, and makes no
   vise spare. Point 7 stays as it is: the strap must press on the stock.

**Why.** A clamp that does not press leaves the part loose in front of a
running tool. That is unsafe, so it must not pass silently (Prime Directive).
The rule for the level is that of a plate under the part: a low plate holds the
post when nothing carries the part, and it is a warning when another carrier
touches. A plate under the part does not make the hold of a clamp a warning: a
plate carries the part, and it does not hold it down.

**Considered and dropped.**

- A warning in each case. A stock that got 2 mm lower would then post with no
  clamp on it.
- A hold for each loose clamp. A clamp that waits beside a vise is usual.
- A hold for a clamp beside the stock. The document does not know what that
  clamp is for.
- Packing that touches the stock at any place. A pad can lie on the stock beside
  the strap and carry the strap with an end that overhangs. That end can bend,
  and the model does not show that the force gets to the stock.
- No finding for a clamp on packing. The user must see that the hold depends on
  a loose part.
- A command that sets the clamp height. The user can also want to move the
  clamp, and the issue asks for the name and the distance only.

**Known limits.** A toe that is 0.05 mm on the stock counts as a clamp that
presses, but in practice it holds nothing. There is no smallest overlap. A strap on a sloped face touches at the high end of it: that
is quiet. If the foot of the clamp stands on something is not read (#8329).
Two pads one on the other are not one piece, so a clamp on them stays a hold.
There is no smallest area of packing under the strap. A pad that is narrower
than the distance between the lines of the check (3.8 mm along the strap and
1 mm across it, at the usual size) can be missed: the clamp then stays a hold.
A stock in a setup that has none is not judged (#8944). A model stock with open
seams reads as full height where a slot is in its side, so a clamp in that slot
is held as steel in the stock. That is a hold too many. The check of steel in
the stock had it before, and it is not changed here.

**Cost to change.** The levels are in one function of
`crates/app/src/seat_check_clamp.rs`. The kind `fixture_clamp_loose` is an
answer to clients: a new name for it is a change for them.
