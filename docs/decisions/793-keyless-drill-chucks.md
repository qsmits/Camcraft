## #793 - Keyless drill chucks on steep tapers

**What was decided.** Offer 0.3–8, 1–13 and 1–16 mm drill chucks on BT30,
BT40, BT50, CAT30, CAT40, CAT50, SK30, SK40, SK50 and ISO30. A chuck
accepts any round shank in its inclusive range. The holder form starts at
1–13 mm when switching to this kind. A shop can choose a size or enter its
own range, nose and sleeve diameters, gauge length and name.

The editor offers a fitting drill chuck alongside a fitting ER holder for
axial tools. It prefers the machine taper, then the current pick's taper,
then BT40. The shortcut prefers 1–13 mm where it fits. A pick changes the
draft. It does not automatically replace the installed holder.

**Why.** The jaws set the range independently of the cutter diameter. A
fixed-bore model would reject intermediate shank sizes. An ER model would
require an extra collet in a component stack. The stepped profile covers
the closed jaws, sleeve and back through the flange. The side view,
revolved mesh and collision bands use that profile. See the [public
dimension tables and envelope calculation](../../assets/tools/SOURCES.md)
for the source sizes, assumptions and limits. These are generic bodies.
The shop should check actual dimensions, especially on extended models.

Drills, reamers and taps are axial applications. A milling cutter in the
same jaws gets a side-load warning in Review and at posting. The warning
does not prevent posting. Collision and other blocking checks still apply.

**Alternatives dropped.** The source tables do not specify a continuous
jaw travel law by shank diameter. Keep a fixed closed-jaw projection
instead of interpolating one. Limit shipped entries to the existing steep
tapers. HSK and straight-shank systems would need separate evidence for
their mounting geometry.

**Compatibility and future cost.** A shipped holder uses its unique entry
name, gauge length and stick-out. A component uses its own name, geometry
and a `DRILL CHUCK min..max` connection. The preceding reader rejects
unknown entries and connection codes on open. Reusing an old bore code
could have silently selected the wrong fit. Preserve these names and codes
as file identifiers. A different envelope or jaw model would need a new
entry or an explicit migration with renewed clearance checks.
