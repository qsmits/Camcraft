## #6367, #7909 - A "Fixed value" height is typed as the program Z

**Decided.**

- The field of a "Fixed value" height has the number of the line under it: the program Z in the work zero of the setup, or the distance along the tool axis for a tilted operation. Before, the field had the stored model Z (-10.0) above a line that said Z -42.000.
- The field converts, nothing else. The stored height, the project file, MCP, the CLI and the posted program keep the model Z.
- Only an edit writes. The shown number typed again, or a click in and out, keeps each bit of the stored height (`heights_row::shifted_field`).
- Where the line claims no program Z (a turned or Z-flipped work zero, a part held in the spindle, work that is not a mill's) the field keeps the stored number, as the line says world Z.
- An offset from a reference is a distance. It does not convert. The clearance and retract radii of the rotary kinds do not convert.

**Why.** The two numbers named one plane, one above the other, and a user who typed the Z of the drawing got a different plane.

**Considered and dropped.** To store the program Z: a moved work zero would then move the cut in the part, and saved jobs would change.

**Consequence.** When the work zero moves, the plane stays in the part and the shown number changes.

**Cost to change.** One function, `field_shift`.
