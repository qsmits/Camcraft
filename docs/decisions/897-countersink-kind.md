## #897 - a countersink tool kind that reads tip_angle as the cone

**What was decided.** New tool kind `countersink` (kind number 28 in the
stamp). It reads `tip_angle` as the included angle of the cone; no new field.
It spots with a Drill operation (Spot, Spot to diameter) and cuts a 2D
Chamfer. Every other drilling cycle is refused by name. The Deburr and
V-carve operations stay on Taper. The tool dialog offers it and reuses the
spot drill icon family with its own icon. Catalog rows are left for a later
slice: a user reaches the kind through the tool dialog, project files and MCP.

**Why.** It follows the spot drill paths (meridian, verify cutter, stock
simulation cone, rest material, `spot_depth`), so it adds no new check.

**What later operations may count on.** The cone, as for a spot drill: the
rest reader credits a countersink its point cone (apex at the tip, no pilot and
no body step), never a flat disc of its diameter. A later rapid or pre-drilled
pocket entry therefore sees the stock outside the cone as standing. The match
on the tool kind in `rest/ahead.rs` is exhaustive, so each new kind needs a
decision there.

**Dropped.** A separate flute or pilot field (a countersink with a pilot is a
Counterbore-style tool and stays out). New catalog rows (no data source yet).

**Cost to change later.** Low: an additive file word. An older build refuses a
file that holds it, by name.
