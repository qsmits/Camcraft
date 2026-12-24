# Sources of the starter catalog numbers

This file records where the cutting numbers of `catalog.json` come from.
The catalog reader does not read this file. A test in
`crates/tools/src/catalog_asset_tests.rs` pins the rule of each section.

## Drills (`DR-` and `DRJ-` rows), feed per revolution (#7200)

Source: Norseman Drill & Tool, "Feeds & Speeds For Drills", public web
page `www.norsemandrill.com/feeds-speeds-drill.php` (read as a printout,
pages 2-3 of 5). The page gives a general rule for twist drills: the feed
per revolution is 0.001 in for each 1/16 in of drill diameter, plus or
minus 0.001 in on the total.

In metric units the rule is `0.016 x D` mm/rev (D in mm), and the band is
`0.016 x D - 0.0254` to `0.016 x D + 0.0254` mm/rev.

Each drill row states a feed of `(0.016 x D - 0.0127) x rpm` mm/min,
rounded down to 5 mm/min. That is between the rule and the low end of its
band: a drill cuts a chip and does not rub, and the stated feed stays at
the low side. The test pins each row between `0.016 x D - 0.0254` and
`0.016 x D` mm/rev.

The rpm of each row did not change. The rows state no tool material, and
their surface speeds (about 310-465 SFM) are above the same page's
200-300 SFM for high-speed-steel drills in aluminium. Lower the rpm for a
high-speed-steel drill; the feed per revolution stays the same.

## Jobber drills (`DRJ-` rows), length outside the holder (#8504)

Source: DIN 338, the full length and the flute length of a jobber drill
for each diameter. The flute length of a row is that of the standard.

`shank_len` is the plain shank between the flutes and the holder. It is
not the whole free shank of the drill: a part of the shank is in the chuck
or the collet. Each row takes this clamped length off the full length:

| Diameter | Clamped length |
|---|---|
| 2 to 4.2 mm | 20 mm |
| 5 to 6.8 mm | 25 mm |
| 8 to 12 mm | 30 mm |

Thus `shank_len = full length - flute length - clamped length`. Example:
an 8 mm drill is 117 mm long with 75 mm of flutes. 30 mm is in the holder,
12 mm of shank is free, and the holder starts 87 mm above the tip.

The clamped lengths are our choice for a usual chuck or collet, not a
value of the standard. A drill that is held shorter or deeper needs its
measured length in the tool. The test pins a clamped length of 20 to 30 mm
for each row.

## Integral keyless drill chucks

These are the public dimension tables used for the generic holder profiles.
All dimensions are in mm. L runs from the gauge line to the nose. Where
the table distinguishes jaw positions, the figures below use closed jaws.

| Integral chuck | Shank range | Body OD | L |
|---|---:|---:|---:|
| [Parfaite BT-KUP](https://parfaite.com/en/product/bt-keyless-drill-chuck/), BT30 KUP08-080 | 0.3–8 | 38 | 80 |
| Parfaite BT40 KUP13-100 / KUP13-130 | 1–13 | 50 | 100 / 130 |
| Parfaite BT40 KUP16-130 | 3–16 | 58 | 130 |
| [Showa general catalog, p. 107](https://www.showatool.com/english/company/pdf/showa_tool_general_catalog-2.bt.pdf#page=72), BT30 / BT40 SDC08-080 | 0.5–8 | 37.5 | 90.5 |
| Showa BT50 SDC08-100 | 0.5–8 | 37.5 | 110.5 |
| Showa BT30 / BT40 SDC13-100 | 1–13 | 50 | 111.5 |
| Showa BT50 SDC13, order code 13293 | 1–13 | 50 | 131.5 |
| [Bilz CNC Tool Holders, NC Drill Chuck](https://www.bilz.de/fileadmin/user_upload/Bilz_Ostfildern__D-E_/Download/kataloge/Deutsch___Englisch/4_Bilz_CNC_Tool_Holders_202407.pdf#page=17), WNDC/1-16-88/BT40 | 1–16 | 50 | 100 |
| Bilz WNDC/1-16-99/BT50 | 1–16 | 50 | 111 |

For the 8, 13 and 16 mm capacities, the nose uses the largest listed
body OD (38, 50 and 58). The generic gauge defaults round the longest
L in each group up to whole mm (111, 132 and 130). The profiles keep
the full OD over the first 8 mm including the jaws and add 2 mm in
diameter at the sleeve. The back covers the larger of the sleeve and
the selected flange. It starts at least 6 mm before the flange and
extends forward at least as far as the library's 45-degree flare would.
It also starts no farther than 54 mm from the nose for capacities up
to 8 mm (70 mm for larger capacities). These limits precede the shortest
listed nose-to-flange spans of 58, 73 and 73 mm. This covers the earlier
wide shoulder of a shorter model, even at the long gauge default.
These steps are design allowances. The model keeps the closed-jaw
projection at every shank diameter. The flange and standoff come from
the selected taper.

The same generic body is available on each steep taper. Check the actual
clamping range, gauge length and outline before use. The minimum bore of
one model does not apply to all models of its capacity. A different gauge
length moves the flange relative to the jaws, even on a shorter chuck.
Extended versions such as the BT50 KUP13-180 need their own length.
