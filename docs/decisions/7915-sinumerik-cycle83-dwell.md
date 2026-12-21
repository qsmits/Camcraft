## #7915 - SINUMERIK CYCLE83 bottom dwell (_DTD), FDEP/FDPR slots, and CYCLE832 minor version

**Decided:** In `assets/posts/sinumerik.cps` (`siemens` language mode):
- For `CYCLE83` (`PECK` with `VARI=0` and `DEEP` with `VARI=1`), write `DTB=0`
  (position 9) when a bottom dwell is requested, and write the dwell in seconds
  at position 16 (`_DTD`):
  `CYCLE83(rtp,rfp,0,dp,,,Q,0,0,0,1,vari,,,,dtb)`.
  When dwell is zero, keep the 12-parameter call
  `CYCLE83(rtp,rfp,0,dp,,,Q,0,0,0,1,vari)`.
- Confirm and document in `siemensCycle` and its signature header (citing
  Siemens "SINUMERIK 840D / 810D Cycles Programming Manual" 04/2006, section 2.3,
  pp. 2-11 to 2-13, and "SINUMERIK 828D / 840D sl NC Programming" 07/2024,
  pp. 945-956) why `FDEP` (position 6, absolute first drilling depth) stays
  empty while `FDPR` (position 7, relative first drilling depth from `RFP`,
  unsigned) receives `fu(p.Q)` and `DAM` (position 8, degression) receives `0`.
- In `powerlineBelowCycle832`, compare `Number(m[2]) < 5` for all minor version
  lengths (replacing the `Number("0." + m[2]) < 0.5` branch), matching Siemens's
  integer `major.minor.patch` `nc_software` numbering (`06.03.18` < `6.5`,
  `06.05.28` >= `6.5`, `6.12` >= `6.5`).

**Why:**
- In `CYCLE83`, `DTB` dwells at each intermediate drilling stroke, whereas `_DTD`
  (position 16) sets the dwell time at final drilling depth only (`0` = same as
  `DTB`). Writing `DTB=0` and `_DTD=dtb` satisfies the stream's bottom-only
  dwell without adding per-peck dwells, while keeping zero-dwell calls in the
  compact 12-parameter form for compatibility with older controls.
- `p.Q` is an unsigned incremental peck depth, not an absolute Z height. Leaving
  `FDEP` empty and placing `fu(p.Q)` in `FDPR` with `DAM=0` sets the first cut
  depth relative to `RFP` and repeats that constant peck depth with zero
  degression.
- Siemens `nc_software` strings (`06.03.18`, `06.05.28`, `6.12`) use integer
  minor versions, not decimal fractions. Treating `"12"` as `0.12 < 0.5`
  falsely suppressed `CYCLE832` on `6.12` powerline controls.

**Considered and dropped:**
- Refusing any `CYCLE83` dwell by name (matching ISO `G73`): simpler and avoids
  the 16-parameter extended signature on very old controls without `_DTD`, but
  blocks valid `DEEP`/`PECK` bottom dwells in `siemens` mode when `_DTD` is
  documented in the cited 840D/810D and 840D sl manuals.
- Computing an absolute `FDEP = rfp - Q`: error-prone with sign/origin changes
  and unnecessary when `FDPR` is defined directly as relative to `RFP`.

**Cost to change later:** Localized to `siemensCycle` and
`powerlineBelowCycle832` in `assets/posts/sinumerik.cps` and their pins in
`crates/post/tests/script_cycles/sinumerik_siemens_cycles.rs` and
`crates/post/tests/script_dialects/sinumerik_language.rs`.
