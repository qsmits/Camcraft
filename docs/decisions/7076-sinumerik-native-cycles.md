## #7076 - Sinumerik 840D post native hole cycles and CYCLE832 switch

**Decided:** Add `controller.sinumerik_language` (`"siemens"` | `"iso_dialect_m"`,
unstated defaults to `"iso_dialect_m"` per #4313) and `controller.sinumerik_cycle832`
(optional `bool`) in `.mch`, expose them to `sinumerik.cps` as `machine.sinumerikLanguage`
and `machine.sinumerikCycle832`, and expose a `declaredOptions.language` selector
(`"machine"` | `"iso_dialect_m"` | `"siemens"`, default `"machine"`). In `siemens`
mode, `sinumerik.cps`:
- Omits `G80` from the preamble and cycle transitions, never emits ISO cycle
  words (`G73`, `G80`-`G89`), and writes native direct calls `CYCLE81` (drill /
  zero-dwell spot), `CYCLE82` (drill / spot with dwell `DTB` in seconds),
  `CYCLE83` (`VARI=0` chip-break peck / `VARI=1` deep-hole peck), `CYCLE84`
  (rigid tap with `PIT` precision check and optional dwell), and `CYCLE85`
  (ream with `FFR`/`RFF` and optional dwell), setting modal `F` before
  `CYCLE81`-`CYCLE83`.
- Refuses unsupported or incomplete forms by name (`BORE`, `BACKBORE`, `FINEBORE`,
  `FLOATINGTAP`, missing `Q` on `PECK`/`DEEP`, dwell < 0.0001 s, missing feed,
  stopped spindle, tap pitch mismatch > 0.01%) while swallowing the refused
  hole's expanded moves so no raw `G1` plunge leaks out.
- Suppresses `CYCLE832` smoothing (writing `; SMOOTHING NOT WRITTEN` once
  when smoothing is requested) when `controller.sinumerik_cycle832` is `false`,
  or in `siemens` mode when `sinumerik_cycle832` is unstated and
  `controller.identity` states an 840D powerline `nc_software` level below `6.5`.

**Why:** Older SINUMERIK 840D powerline machines without the ISO dialect M option
alarm on `G73`/`G80`-`G89`, and older 840D powerline controls without
`CYCLE832` (configured via explicit `controller.sinumerik_cycle832 = false` or
`840D` powerline `nc_software` below `6.5`) must skip smoothing.
Using direct per-hole `CYCLE8x` calls with `RTP=R`, `RFP=R`, `SDIS=0` executes
once at the already-seated `(X, Y, R)` point (explicitly positioned in the
same section before the call because `CYCLE81`-`CYCLE85` carry no `X`/`Y`),
honors the stream's hop traverses between holes without risking modal `MCALL`
double-drilling on retract moves, and keeps all existing ISO dialect M goldens
byte-identical when unstated.
Supporting both an explicit `sinumerik_cycle832` boolean and `controller.identity`
powerline version detection avoids guessing on ambiguous `nc_software` strings
(such as 840D sl `4.5` vs 840D powerline `6.3`).

**Considered and dropped:**
- Using `MCALL CYCLE8x(...)` modally with X/Y blocks: Camcraft's drilling
  stream moves to `RetractPlane` (above `R`) between holes, which would force
  opening and cancelling `MCALL` around nearly every hole and risk re-triggering
  drilling on hop rapids.
- Mapping `BORE` (`G86`) or `BACKBORE` (`G89`) onto `CYCLE86`/`CYCLE89`:
  such cycles require oriented spindle stop (`POSS`) / lift-off vectors
  not carried by `CycleKind::Bore` / `BackBore` / `FineBore`, so refusing
  them by name upholds the Prime Directive.
- Inferring `CYCLE832` solely from `nc_software` without distinguishing
  powerline from `840D sl`/`ONE`/`828D`: would falsely suppress `CYCLE832` on
  `840D sl` software releases (e.g. `4.5`).

**Cost to change later:** Additive to `.mch` and `sinumerik.cps`; adding
`MCALL` compression or machine-stated `CYCLE86` orientation/lift-off parameters
later is localized to `siemensCycle()` in `assets/posts/sinumerik.cps` and
additive machine keys.
