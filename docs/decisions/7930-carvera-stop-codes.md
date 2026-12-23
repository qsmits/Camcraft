## #7930 - Refuse M0 and M1 stops in the Makera Carvera post

**Decided.** Remove `afterModes = true` and the `optionalStop` (`M1`)
declared option from `assets/posts/carvera.cps`. Every `AfterOperation`
stop (`stop`, `optional-stop`, `home`) and every multi-setup `SetupChange`
stop is refused by name through the post engine's `afterModes` door,
directing multi-setup jobs to **One file per setup** or **Run straight
on** under **Between setups**. Consecutive same-tool `M6 Tn` suppression
(`loadedTool`, #3445) remains active. Pinned in
`crates/app/tests/carvera_post.rs`, `crates/app/tests/between_setups.rs`,
and `crates/post/tests/recorded/golden/carvera/live_then_stop.refusal`.

**Why.** Public Carvera firmware sources show that stock Makera firmware
does not halt on `M0` or `M1`:

- `https://github.com/MakeraInc/CarveraFirmware` (`master`):
  `src/modules/robot/Robot.cpp` lines 800-802 comment out `case 0:` (`M0`
  feed hold). `src/modules/utils/player/Player.cpp`,
  `src/modules/communication/GcodeDispatch.cpp`, and
  `src/modules/utils/simpleshell/SimpleShell.cpp` handle neither `M0` nor
  `M1`.
- `https://wiki.makera.com` (Supported Codes): lists `M3`, `M5`, `M6`,
  `M7`, `M9`, `M30` ("no action on the Carvera"), and `M105`; neither `M0`
  nor `M1` is listed.
- `https://github.com/Carvera-Community/Carvera_Community_Firmware`
  (`Dev`, documented at
  `https://carvera-community.gitbook.io/docs/firmware/supported-commands/mcodes`):
  `src/modules/robot/Robot.cpp` lines 1304-1306 also leave `M0` commented
  out. `src/modules/utils/player/Player.cpp` lines 407-411 handle `M1`
  only during SD playback when Community-Firmware-only `M334` is enabled.

Posting `M0` or `M1` to a stock Carvera would run straight into the next
operation or setup with no pause (violating the Prime Directive).

**Dropped.**
- Keeping `M0` / `M1` with a comment: rejected, because stock firmware
  ignores both words silently.
- Emitting Smoothieware `M600` (suspend) for `stop`: rejected, because
  `M600` is not in Makera's supported-codes table and `Player.cpp` line
  876 refuses `M600` when not playing a file from the SD card ("Can not
  suspend when not playing file!"), so streamed jobs would not pause.
- Emitting `M1` for Community Firmware only: rejected, because stock
  Makera firmware ignores `M1` and `carvera.cps` targets stock Carvera,
  Carvera Air, Z1, and Z1 Pro machines.

**Cost to change.** Small: if Makera firmware adds a verified stop word
that halts both SD playback and streamed jobs, re-add `afterModes = true`
and a stop handler with a citation to the firmware release.
