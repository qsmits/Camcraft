## #7144 - LinuxCNC manual-load tool stops (`manualLoadTools = true`)

**What was decided.**

- `assets/posts/linuxcnc.cps` declares `manualLoadTools = true` and implements
  `onToolChange(number, name, manual)` + `unloadManual(lift)` using LinuxCNC's
  `(MSG, LOAD T<n> <name> BY HAND - NO TOOL CHANGE)` / `(MSG, REMOVE T<n> <name> BY HAND)`
  messages and `M0` program stops, omitting `Tn M6` for hand-loaded tools.
- A hand-loaded tool always gets its own `G43 H<n>`, also when the option
  `writeToolLength` is off (review of #7615). With the option off the M6
  remap applies each changer tool's length, but a hand-loaded tool gets no
  M6, so no remap runs for it: without its own G43 it moves on the length
  of the previous tool. Pinned by
  `a_manual_tool_applies_its_length_when_the_remap_does`.
- Shipped LinuxCNC first in its own PR (`Refs #7144`) rather than modifying all
  14 `M6` posts in one diff.

**Why.**

- LinuxCNC uses the same RS-274/PathPilot `(MSG, ...)` + `M0` dialect as
  `assets/posts/tormach.cps` (#7127), and `#7144` asks to add posts one post
  at a time from each dialect's own message and stop syntax.
- Keeping this PR scoped to `linuxcnc.cps` keeps the safety-floor post diff
  small and leaves the remaining `M6` posts open on `#7144`.

**What was considered and dropped.**

- Modifying all `M6` posts in one PR: dropped to keep each post dialect review
  small and focused.
