## #7518 - Brother HS-70A wire EDM post (brother-hs-wire.cps)

**Sources.** Three Brother manuals, used for behaviour only (no text is
copied). Page numbers are PDF pages.

- [70A] Brother HS-70A Wire EDM Safety and Operation Manual (2004), 56 pages.
- [50A] Brother HS-50A Maintenance Manual (1999), 628 pages, a scan (OCR).
  The alarm list (pages 95-123) states most of the program rules.
- [300] Brother HS-300 Wire EDM User's Guide (1987), 134 pages, a scan
  (OCR). Pages 2-4 are a dealer note about the "COMS" transfer program.

The HS-70A Programming guide was not available. The HS-70A control is a
later model of the HS-50A control (same keys, same 3-digit M codes).

**Facts used** (confidence H = stated for the HS-70A or a sibling with no
reason to differ; M = stated for the HS-50A or HS-300 only; L = inferred):

| Fact | Source | Conf |
|---|---|---|
| Axes X Y Z U V; B is an option | 70A p40; 50A p97-100 | H |
| Programs are selected by number | 70A p51 | H |
| M02 or M30 ends the run; no end code is an alarm | 70A p55; 50A p121 | H |
| At most 128 characters and one M code in a block | 50A p121 | M |
| A comment opens and closes in one block | 50A p122 | M |
| G02 / G03 with I J; I J with R, or start = end, is an alarm | 300 p35, p130; 50A p121 | M |
| I J are increments from the arc start | 300 p4 (dealer note), p35 | M |
| Older controls read integer µm words; decimals from the HS-350 on | 300 p4, p35 | M / L |
| G90 is a known code | 300 p4 | M |
| The operator stands the wire on the start point, then starts | 70A p48-50 | H |
| G42 H offset, G40 cancel at the threading point; offset starts on a line | 300 p35, p130; 50A p120, p181 | H / M |
| Taper heights are parameters; G250 cancels taper; the taper-on code is not stated | 50A p117-120, p181 | M |
| G210 U calls a stored condition | 50A p109 (OCR) | L |
| No F word in programs | 300 p35 | M |
| M00 holds the program (slug, second-cut condition) | 300 p128, p130 | H |
| M522 threads (AWT); the wire-cut code is not stated | 50A p117; 70A p36 | M |
| Machine lock and dry run check a program | 70A p37, p44; 300 p50, p72 | H |
| No stroke values in any manual | - | gap |

**What was decided.**

- A post of its own (`brother-hs-wire.cps`, "Brother HS Wire EDM"), with
  the Brother words in the post. It does not read `edm.codes`.
- `%`, an `O` line (4 digits, from `program.number`), `G21` / `G20` and
  `G90`. Each word that no manual confirms for the HS-70A is a declared
  option with the common ISO form as its default: `numberFormat`
  (decimal point; integer µm for older controls), `startPoint` (`G92`;
  work offset), `unitWord`, `programNumber`, `conditionCall` (`M00` stop
  and a note; `G210 U<n>`), `lineEnding`.
- `G92 X Y` at the first start point, because the Brother workflow puts the
  wire on the start point before cycle start. Later start points are `G0`.
- `G40` after each threading; the kerf is in the path; no `G41` / `G42`.
- No AWT codes: `M00` stops to thread, to load the condition, and to cut
  the wire. A skim stops (`M00`) for its condition, as the HS-300 example
  does for a second cut.
- Both stop asks (optional and program stop) are `M00`, because `M01` is
  not confirmed. A trip home is refused.
- Taper, 4-axis, an angle word and a leaning move are refused by name:
  the taper-on code is not known.
- The post refuses a block of more than 128 characters, or with two M codes.
- `M02` ends the program (it works on all three generations).
- The machine file states no travel, no guide height and no taper limit
  (no manual gives them). Its two conditions are EXAMPLE values.

**Why.** The output is correct or it is refused. Where the manuals are
silent, the post writes the most common ISO form and the doc
`docs/user-guide/brother-hs70a-first-test.md` asks the tester. An unknown
word on this control gives an alarm on load (HS-50A alarms 8700-8705), so a
wrong default stops visibly; it does not move the wire.

**Considered and dropped.**

- Reuse `wire-iso.cps` with a machine file of `edm.codes`: the Brother
  differences (G92 start, 128-character and one-M rules, M02, no G17,
  integer µm option) are not machine codes.
- Control offset `G42 H1` as on the HS-300: it needs the offset register
  set right at the control; the wire-centre path is safer for a first test.
- `G250` at each threading point: it is an HS-50A code that is not
  confirmed for the HS-70A, and the post writes no taper.
- `M30` at the end: `M02` is in all three manuals.

**Cost to change later.** The goldens under
`crates/app/tests/golden/nc/brother-hs-wire/` pin the output. A confirmed
answer changes one option default or one word, and its golden.
