## #4534 - Preserve open-chain Chamfer endpoint caps with Tip offset

**The open-chain path uses three distinct endpoint/offset rides.** Each
cap Plunges at its selected endpoint. The entry cap then Feeds at
`corner_z` along the original run through the blend distance. The interior
ride Feeds at `tip_z` on the offset band. The exit cap Plunges at its
selected endpoint, then Feeds back through the blend at `corner_z`.
Rapid moves join the rides. Every lateral Feed stays at one Z.

**Why:** The old lateral Feed changed XY and Z together. It swept the
translated cone into the part before the selected endpoint cap. Point-only
caps removed that gouge but left an uncut ridge between the selected endpoint
and the offset band. The contiguous cap feeds cut that ridge. The path
changes cone planes only in the air.

**Dropped:** The old air-lead path at `tip_z` did not preserve the selected
endpoints. Point-only endpoint Plunges left uncut stock. Standalone short
Feed islands added unnecessary cut transitions. Neither choice gave the
endpoint and interior one contiguous safe ride.

**Trade-off:** The cone point sits at the chamfer corner while a cap Feed
runs at `corner_z`. A positive Tip offset keeps that point out of the
interior offset band, but it does not avoid the point in the two cap rides.
The air-side sweep check stays conservative and tests the existing air leads.
The blend distance follows the offset curve, so a curved end keeps this
distance as an approximation.

**Compatibility:** The 0 mm Tip offset path remains unchanged. Its captured
open and closed toolpaths stay unchanged. A run that cannot hold two blend
distances still returns the exact "has no room to join the end caps" refusal.

**Evidence:** The route pin first found no cap Feed on the reviewed route.
The raw-stock pin first found an entry height of 19.573692359054256 mm,
where the chamfer plane was 19.51 mm. A local old-route mutation made the
mid-wall endpoint pin report 748 gouge cells, with the worst depth
0.0879068490141286 mm at (-10.49, 19.99). The corrected route passes that
pin with zero gouge cells. The raw-stock pin reads the chamfer height at
the entry cap, both cap-band transitions, the interior band, and the exit
cap without `credit_breaks`. All seven readings equal 19.51 mm.

**Tests:** The route pin passed in 11 s. The 0.1 mm mid-wall endpoint pin
passed in 5 s on a 0.02 mm grid. The 2.0 mm raw-stock pin passed in 2 s on
a 0.02 mm grid. The 1.5 mm short-run pin passed with the exact refusal
text and returned no path. Both complete zero-offset captures passed in
2 s. Motion clippy passed. The quick gate passed all 94 steps in 42.7 min.
The named example catalog suites passed in 44 s, 3 s, and 3 s. The light
gate passed all four steps and 11 light twins in 48.9 min. No golden file
changed.

**Cost to change later:** A return to one combined ride must prove that every
lateral Z change stays in air for every cone angle and endpoint shape. It
must also restore the endpoint, route, raw-stock, refusal, and captured
compatibility pins.
