## #4750 - SainSmart Genmitsu 3030-PROVer Ultra as a machine file

One library machine on the **Grbl 1.1** post, in the style of the #3071
hobby routers (`docs/decisions/3071-hobby-routers.md`).

## Sources, value by value

SainSmart's product page for the Ultra
(`https://www.sainsmart.com/products/3030-prover-ultra`) and the
Genmitsu 3030-PROVer Ultra user manual (mirrored at
`https://manuals.plus/asin/B0G4DXP9N3`), read 2026-11-28 through search
summaries. The SainSmart pages refused a direct read (HTTP 429).

| Value | Source figure | File |
|---|---|---|
| Work area | 300 x 300 x 78 mm | X 300, Y 300, Z 78 mm |
| Spindle | 710 W, 6000-30000 RPM | 6000..30000 rpm, 0.71 kW |
| Controller | GRBL 1.1h | Grbl 1.1 post |
| Max speed | 2,000 mm/min | 2000 mm/min feed and rapid, X Y Z |

## Decisions

- **Chosen: the Ultra, not the Max.** The 3030-PROVer Max has a 300 W,
  12,000 rpm spindle. The Ultra has the 710 W spindle that the owner has.
  The two share the frame and the work area.
- **Chosen: the work area 300 x 300 x 78 mm.** The manual gives a slightly
  larger travel (X 313.5, Y 307, Z 78.5 mm). The smaller product-page
  figure is the safer limit for the travel check. Dropped: the manual
  travel.
- **Chosen: 2,000 mm/min as feed and rapid on each axis.** Grbl rapids at
  its maximum rate, so the one stated speed is both. The Makera Z1 Pro file
  states its single figure the same way.
- **Chosen: no `safe_retract` and no coolant**, as for the #3071 frames: no
  maker figure states where machine Z0 sits, and no coolant ships.
- **Chosen: `kind: router`**, as the other hobby frames.
- **Open: the spindle speed control.** The manual names six speed levels on
  the spindle. If the S word does not set the speed on this machine, the
  rpm range is still the right limit for the check.
