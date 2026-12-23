## #8076 - Grbl 1.1 post: an A that turns in an operation (slice 2)

**What was decided.** On the machine model "Grbl 4-axis", `grbl.cps` posts an
operation whose `SectionMode` is `simultaneous 5-axis` when an A about +X
reaches each of its poses. This replaces one refusal of
`8076-grbl-indexed-a.md` ("an A that turns inside an operation"). All its other
refusals stay, turned setups (slice 3) included. Every other machine file keeps
its output and its refusal text.

- *A turns between cuts* (a rapid): the index of slice 1. `G53 G0 Z<safe_retract>`,
  `G0 A..` alone, within -180 to 180; then `G0 X Y`, and `G0 Z` to the end of
  the last such rapid. Z stays up over a chain of turning rapids. No `G93`.
- *A turns in a cut* (a feed): `G93`, with an F on every `G1`. `G94` is a block
  of its own before the next move of any other kind, and at the section's end.
  The first feed after it must state its own F.

**The law of F.** F = f / L, in 1/min.

- f is the operation's feed in mm/min.
- L is the length in mm of the path of the tool tip *on the turning part*, while
  X Y Z and A all run straight from the last posted words to the new ones.
- *A pure rotation* (no X Y Z word changes) has L = the arc of the tip, radius
  times angle. F is not read as degrees per minute.
- *A move of no length* with a turn (the tip is on the A centerline) has no
  time: refused. A piece where no word changes is not written.
- F is floored to 0.001, never rounded up. The tip is never faster than f, and
  slower by less than 0.001 / F of it.
- A move is split into 2^k pieces until the tip stays within 0.005 mm of the
  straight move on the part; over 256 pieces it is refused. `linuxcnc.cps` uses
  the same two numbers.

**Refused by name**, each with a pin: an arc while A turns; a drill cycle in
such an operation; an A past the stated travel, in a cut or between cuts; X, Y,
Z or A over its own `max_normal_speed`, or moving with none stated; a tip that
moves no distance; an F under 0.001; a feed with no rate, also the first one
after `G93`; a half turn in one feed; a first move that is a feed; a path that
still bows after 256 pieces; a move with no
angle while A is not at 0; a B or C tilt.

**A move with no A word.** At A0 it is upright, by each reading. While A stands
at another angle, in an operation that turns A, it is refused, and the message
names the angle. The missing word has two meanings:

- In the stream of the app (`post::dump`) it means that the pose that stands is
  held: the letters are modal, and the move states no axis. The first move that
  does state the upright axis after a tilt gets `A 0 B 0 C 0`.
- The `.cl` text (`cl::text::to_text`) leaves the word out both for an exactly
  vertical axis and for a move that states no axis.

So `A0` would turn the part where the stream says "hold", and "hold" would lean
the tool where a `.cl` text says "upright". The refusal costs no generated
operation its upright moves: they state A0, and they post like each other angle.
`programTurnsInCut` reads a missing word as the pose that stands.

**How the axis limits are judged.** Distance of the axis on one line times F,
against `max_normal_speed` of that axis in the machine file. The script had only
the fastest linear axis (`machine.feedRateMax`), so the engine now also gives
`machine.linearFeeds`. The header needs to know about `G93` before the first
record, so the engine gives `programTurnsInCut`. No other script reads them.

**Open: the maintainers decide.**

1. *Refuse or slow down at an axis limit?* `linuxcnc.cps` and the PathPilot post
   take the longer of the two times, so the cut slows down with no message. This
   post refuses, and names the feed that the move permits. It is the stricter
   reading, and it costs the user: at 3,600 deg/min a tip 6 mm from the
   centerline can cut at 377 mm/min at most.
2. *The A travel of the template* stays -180 to 180. A cut that goes on past 180
   is refused until the user states a longer travel. `linuxcnc-4axis.mch` states
   -3600 to 3600. A long travel is right only for a table and a control that
   have it.
3. *Decisions 1 and 2 of slice 1* (is A in this post, what turns it on) stay
   open, and this follows them.

**Where each dialect choice comes from.** Documentation only; no firmware source
was read.

| Choice | Page |
|---|---|
| `G93` and `G94` are read | Grbl wiki, "Grbl v1.1 Commands", modal groups (https://github.com/gnea/grbl/wiki/Grbl-v1.1-Commands); grbl-Mega-5X wiki, "Grbl Commands": "G93 (inverse time mode), G94 (units per minute mode)" (https://github.com/fra589/grbl-Mega-5X/wiki/Grbl-Commands) |
| In `G93` a move takes 1/F minutes, and each `G1` needs an F | RS-274/NGC (NISTIR 6556, 3.5.19). The Grbl pages do not say it. The FluidNC wiki says it for its own control |
| A in degrees, its speed in degrees per minute | grbl-Mega-5X wiki, "Grbl Configuration": `$110`-`$115` "mm/min; degree/min", `$130`-`$135` "Max travel, mm, degree" (https://github.com/fra589/grbl-Mega-5X/wiki/Grbl-Configuration) |
| The control has its own limit for each axis | The same page: it slows a move that would pass the maximum rate of an axis. Its `$11x` can differ from the machine file |

**Considered and dropped.**

- `G94` for a turning cut: no page says how F is read on a move that mixes
  millimetres and degrees. F of `G93` does not depend on it.
- `G94` in degrees per minute for a pure rotation, as `linuxcnc.cps` writes:
  the LinuxCNC manual states that reading, the Grbl pages do not.
- A turn between cuts at the operation's retract height, as `linuxcnc.cps`
  posts it: an uncoordinated rapid can leave the arc around the part.
- An A that counts on between cuts: at the safe height it can turn back, and
  a shorter travel is enough.

**Not verified: only a bench test can settle it.** Nothing here ran on a
control. In addition to the list of slice 1:

- A `G93` line that mixes X Y Z and A takes 1/F minutes, and all four axes start
  and stop together.
- A `G93` line that turns A alone takes 1/F minutes.
- The build limits the speed of A by itself, and to what value.
- A sender and a control buffer keep up with short lines at a high F.
- The A soft limit agrees with the file's travel after a cut past 180.

**Cost to change later.** One script and its tests. Decision 1 is one function
(`rateOk`).
