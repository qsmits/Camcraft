## #9758 - The View menu stands in the bar beside File

**What was decided.** A menu "View" stands in the top bar beside File, drawn
with the kit's own bar control and menu popup, always there (ribbon open or
folded, all cards closed). Its rows are flat: a check row for each card
(Browser, Properties, AI Chat), Ribbon, a separator, the group "Debug"
(Operation graph, Debug info), a separator, and the group "Panel setups":
each saved setup by name (all of them; the kit menu scrolls), "Save current
setup…", "Delete setup" (a submenu with the names), "Open as at the last
close" (a check row) and "Reset to default". Theme is not repeated: it is in
Settings. Nothing is added to the ribbon. The two switches of the kit's panel
host `live drag` and `float on empty drop` are on, as in SolidCraft.

**"Save current setup…" opens the present window for the name** until the small
name dialog of the next pull request replaces it; the rest of the old window
is in the menu. The command search "Panels" opens the View menu.

**The Operation graph and its setting.** The setting "DEBUG Operation graph"
is gone from Settings, and no code reads it. The card is the one truth: the
View row opens and closes it, and a saved setup can hold it open as for each
other card. The stored value in `prefs.json` is not read; the field stays in
the prefs file format of the app crate and is written as off. Removing it
from that format is left for a later change.

**Reset to default.** It gives the layout of a new window: the arrangement of the
engine is replaced by the default, the folds and the card below the view are
forgotten. A test compares the arrangement after the reset with a new window
after cards were closed, floated, folded and resized.

**Visible places.** A test lists each command of the command table with a
visible place, or in a list "search only" with a reason. The list is empty.

**Considered and dropped.**
- A submenu "Panels": one more click for no gain, and the Debug group needs
  the room of a flat list.
- Keep the setting and switch it along from the View row: the card and the
  setting could then differ (the card closed by its x, the setting on).
- A button in the ribbon: the ribbon is for actions (UI owner, 29 December).

**Cost to change later.** The rows are one function (`view_menus::panels`).

## #9759 - The drag of a card shows where it lands

**What was decided.** The two switches of the panel host that SolidCraft sets
are on, always, with no setting: `live drag` (the outline of the landing while a
card is dragged) and `float on empty drop` (a drop on the free view makes the
card float there). The host runs with `Motion::Reduced` since its first
commit (#5229); no decision for it is on record and it is left as it is.

**Why.** Without them a drag shows only the name of the card at the pointer, and
the cards look as if they cannot be docked.

**Considered and dropped.** A setting for the preview: SolidCraft has one, but
the owner wants the same behaviour as in SolidCraft, and a setting would be one
more place for a user to look.

**Floats and the bottom (#9759).** The default and seed height of a card is 240
points (it was 600): a float was stored under the window and drawn clamped, and a
card dropped at the bottom was refused for no room. Bottom cards are 120 to 480
points high (`set_bottom_heights`, as SolidCraft; the Issues card keeps its own).
`workspace/float_room.rs` stores the drawn rect of a free float once the pointer is
up. It runs before `settle`: after it, a clamp on a window resize looked like a move by
the user and the float was swallowed into the zone below the view. Pins: a float
survives a window that shrinks and grows, with the width of the side column.
