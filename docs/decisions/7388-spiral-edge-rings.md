## #7388 - The Rotary Flow spiral closes each band edge with a ring

**What was decided.**
1. On a full band, the Spiral link's continuous spiral (#5584) now walks
   one extra revolution along each guide: a ring at cross 0 before the
   wind, and a ring at cross 1 after it (`rotary_flow_spiral::spiral_band`,
   `EdgeRings`). Each ring is joined to the wind by the same seam handover
   that joins one revolution to the next, so there is no retract and no
   new link move. The plunge point and the exit point are unchanged: the
   entry ring starts at the wind's old entry station and ends where the
   wind starts; the exit ring starts where the wind ends and ends at the
   old exit station.
2. Only a band's own edges get a ring. The first band of a pick rings
   both edges. A later band of a stacked pick rings only its exit edge,
   because its first edge is the previous band's last cut (its exit ring,
   or the pass family's last pass). A single-chain lap band has no edge of
   its own and gets no ring.
3. The interior of the wind is unchanged, station for station. The Lap
   link (`SpiralLap`), the Lift link and every open band never reach the
   spiral, so their programs are unchanged.

**Why.**
- Revolution `m` walks cross `(m + u) / spans`. Alone, the wind's first
  turn climbs off the first guide and its last turn arrives at the second
  guide only at its end. So over the first and last half turns the cut
  stood up to one stepover off each guide. On the reporter's oval that was
  up to 3.3 mm with a 1/4 in ball, past what the ball's cusp reaches.
- A ring is the guide's own pass: the same station oracle, push-out, chord
  walk and swept-ball law that the pass family's edge pass and every spiral
  revolution use. The kernel proves it as it proves the wind, so it adds no
  new gouge read.
- Pins: `tests/rotary_flow/spiral_edges.rs` (a stadium wall about Z, both
  closed boundary loops picked, Spiral link: every 5 degree azimuth bin
  holds a cut within half a stepover of each guide, the station and swept
  gouge reads hold, still one plunge and one feed out; the SpiralLap full
  band and a Spiral open band keep the digests read off the kernel without
  rings), and `rotary_flow_spiral_ring_tests.rs` (the bare wind is a
  bit-for-bit run of the ringed one, and each ring stands on its guide's
  station and turns one revolution; which edges each band rings).

**Dropped alternatives.**
- A run-in and run-out that ramp the cross parameter: the wind's first
  revolution already ramps from cross 0 to one stepover. A ramp that
  reaches the guide over the whole turn needs a revolution at cross 0
  anyway, which is the ring. A steeper ramp packs more than a stepover into
  one turn and breaks the stepover law the scallop reach is built on.
- Stretching the wind so that its first and last revolutions run at cross 0
  and 1 (spans - 1 steps over spans revolutions): every revolution of the
  program moves, so the interior is no longer the shipped program, and the
  stepover grows.
- Only noting the wedges by name: leaves stock that the op's tolerance
  does not allow, when a ring removes it at the cost of two revolutions.

**Cost.** Two revolutions per band (one on a later stacked band) of extra
feed. The spiral note keeps counting the wind's own revolutions ("one
continuous spiral of N revolutions", which existing notes and pins read)
and appends ", closed by a ring on each edge" (", closed by a ring on its
exit edge" on a later band), so the part turns N + 2 (or N + 1) times in
all. On the reporter's oval the note reads 27 revolutions and the machine
turns 29.

**Refusals.** A station or seam crossing that the push-out refuses on a
ring names "the entry ring" or "the exit ring"; on the wind it names
"revolution m", as before.
