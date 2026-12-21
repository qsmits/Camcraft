## #7344 - Rotary Flow: one straight chord across a flat, the tool normal to it, A held (slice 1)

### The pose law freezes on a flat and blends back to the radial beside it

Chosen: a new module, `rotary_flow_flat.rs`, holds a pose law that
depends on the station's azimuth only. Each flat F has its normal's
azimuth `phi`, and the span `[phi + lo, phi + hi]` of the ball-centre
line over it. On that span the pose is F's normal, a constant, so A
does not move. Over a blend of width `max(-lo, cap)` before the span
(and `max(hi, cap)` after it) the pose azimuth runs linearly from the
station radial to `phi`; where half the round ground to the next flat
is narrower, the blend takes that half and is steeper. (The #7169
oval needs this: the rotary axis stands off the middle of its flats,
so each flat spans about 96 degrees of A, 38 on one side of its normal
and 57 on the other, and the full blends of the two flats would meet.)
Everywhere else the pose is the station radial, bit for bit. `rotary_flow_frame::tool_axis` reads the law, and
the emitter (cut moves, plunges, retracts, indexes, the opening) and
the lead planner read `tool_axis` where they read `station_radial`.

Why:
- For a ball nose the ball-centre path does not depend on the pose.
  The stations stay as planned; only the tool axis changes.
- With a constant pose the swept ball keeps its height over the flat
  along the whole chord. A turning pose lifts the ball by
  `r (1 - cos(turn / 2))` mid-chord: 0.02-0.11 mm on the #7169 oval
  chords, 0.385 mm for one whole-flat chord with the 1/4 in ball.
- A pose that depends on the azimuth only is constant along a radial
  line. The radial plunge, retract and exit over a flat therefore hold
  one pose, and nothing else in the emitter has to change.
- The law is continuous everywhere, so the walk can split any blend
  chord until its turn fits. A blend is never narrower than `cap`, so
  it never needs more than a few chords per `cap` of turn.

Dropped:
- The true section normal everywhere (the closest-point contact normal,
  projected perpendicular to the axis). On a round part it reads facet
  normals, not the radial, so every round program would move, and it
  jumps at sharp edges. A later slice can take it where it pays.
- A pose jump (a pivot in place) at the flat's ends. The guard charges a
  pivot's whole swing, and the walk cannot split a jump.
- A user option (radial or normal-to-section). Slice 1 changes no
  program that has no qualifying flat, so the option is not needed to
  keep round parts as they are. Slices 2-4 can add it when the law
  reaches leads and Guided.

### Along the axis the law holds only over the flat's own length

Chosen: each flat also keeps its axial extent `[z0, z1]` (its facets'
extent along the axis). Within `za = min(r, (z1 - z0) / 2)` of either
end the pose's azimuth turns linearly back to the radial, and past
the ends the pose is the radial. Only the middle part holds the pose
and freezes chords.

Why: the law first read the azimuth only, so on a flat shorter than
the bar, the round stock beside it also took the flat's pose: on the
#7380 review's probe (a D-flat over z 10-20 of a round bar 0-30), 498
feeds over plain round stock leaned up to 35.3 degrees off the radial.
It was safe there (no gouge, the same rest, no shank or holder hit),
but Rotary Flow has no shank or holder check, and the radial is clear
by construction over round stock. With the axial limit no pose off the
radial stands past the flat's axial ends (the azimuth blends beside the
flat do pose round ground, by design, within the room the rule above
gives them). Pinned: on that probe no feed past z 10-20 leaves the
radial, and feeds over the flat hold the pose.

Dropped:
- Blending outside the flat's ends (over the round stock). That puts
  tilted poses back over the round stock, which is what this limit
  removes.
- A tilt bound in place of the limit. It would still tilt the tool
  over round stock where nothing needs it.

Cost: a strip of `r` at each end of a flat is cut as before #7344
(its chords split for their pose turn) instead of in one chord.

### Which faces are flats

Chosen: the facets whose planes stand parallel to the axis (`|n . dir|
<= 1e-9`) and whose own (wound) normal faces away from the axis,
grouped into near-flat faces: a facet joins a group when its
three vertices stand within `tol / 4` of the group's seed plane and its
normal within 0.01 rad of the seed's. A group is a flat when its
centre-line span is wider than `cap`, the radial turn whose blend drift
is `tol / 2` (the turn #7278 allows one chord), and when each of its two
blends gets at least `cap` of round ground (half the room to the next
flat's span, read against every flat found, so a corner drops both of
its faces), and when its plane bounds the part over the flat's length:
no part of a facet over the axial range `[z0 + tol, z1 - tol]` (each
facet clipped to it) stands more than `tol / 4` outside it. Its length
(the axial extent above) is the longest run between its own vertex
stations over which its section spans its whole width within `cap` of
arc on the centre line, read at both ends of each gap from the facets
that span the gap, and it holds only the narrowest section over that
run. The law is off
with a lateral shift or a lean (lead or lag).

Why:
- `cap` is exactly where the radial law starts to split a chord for its
  turn. A narrower face is already one chord under the radial law.
- Facets of a tessellated round face span a few degrees each, under
  `cap`. Chained near-flat facets of a round face deviate from a plane
  by `tol / 4` long before they span `cap` (for any ball smaller than
  the part), so no round face freezes.
- Two zones that meet are a corner (a square or hex bar). The pose must
  swing from one normal to the next there, which needs its own law and
  an A-rate cap (slice 2).
- The #7380 review found the first rule (every face turned to look
  away from the axis) froze a slot's walls as outward flats: 69.8
  degrees of lean on the round ground beside a partial-length 8 mm
  slot. A wall that faces the axis is never ridden by the ball from
  outside. The bounding-plane test says the same thing without trusting
  the winding: the solid stands behind any such wall, outside its
  turned plane. It also drops a keyway's or a pocket's floor, which
  faces out but has walls standing over its plane, so a ball on the
  floor's offset line does not ride it alone. When the plane bounds
  the part, the ball on its offset line touches nothing but the flat.
- The span is read over the whole face, so a face whose section
  narrows along the axis would hold its widest span where the ball
  rides round ground past the face's real edge: the delta review of
  #7380 read 35.5 degrees of lean on a cone (R 20 to 14) cut by the
  plane y = 15, 4.5 mm past the flat's edge. The flat therefore holds
  only over a run where its section is whole within `cap`, and only on
  the narrowest section of that run. No vertex stands inside a gap
  between two neighbouring vertex stations, so the edges that cross it
  are fixed and each moves linearly across it. Each end of the section
  is the extreme of those edges. On one valid sheet the same edge stays
  extreme, but overlapping shells (a multi-body mesh never booleaned)
  can have the extreme edge change inside the gap. The section's outer
  edges are the lower and upper envelopes of the edges' lines; a lower
  envelope peaks (and an upper one dips) at an end of the gap or at one
  of its vertices, so the section is read there: exact for the
  section's outer edges, and no held edge stands past the face's outer
  edges anywhere on the run. The envelopes are built by the convex-hull
  trick, O(k log k) for k edges. The section is read as the hull of its
  edges: two pieces side by side with a hole between them read as
  whole (the hole is not ridden by the ball as a flat, and the guard
  still proves every move). The round-4 pre-review of #7380 found the
  two-end reading held x 12.99 over two crossing shells whose union
  ends at x 9 at z 5 (35.45 degrees of lean); the round-5 pre-review
  found reading every pairwise crossing O(k^3) per gap (480 s on a
  26k-facet flat of two coplanar layers). A gap
  that no facet of the face spans, such as a groove across the flat,
  breaks the run. The round-3 pre-review of #7380 found the first form
  of this rule (the section read only at the stations, from every facet
  touching them) held across a groove: 39.15 degrees of lean over a
  groove R 13 across a D flat y = 14. Pinned: the cone holds over
  z 0 to 11.5 only; the mirrored cone (R 14 to 20) holds only at its
  wide end; a flat whose one edge retreats holds until it has retreated
  a cap; a shaft stepped R 20 / R 15 under y = 14 holds over z 5 to 20
  only; the grooved D holds over z 5 to 15 only and reads the radial
  over the groove, in the law and through the kernel; two crossing
  shells hold only on their union, in the law and through the kernel;
  two shells crossing at s = 1/6 hold at the crossing (x 12.667); one
  face over one gap holds on its far end's width; a 26k-facet two-layer
  fan reads in 0.17 s (release; the pin bounds it at 10 s). A check that
  reads the mesh's own section of the plane at 200 stations of each
  held run (never a formula) passes on every shape fixture.
- A run whose narrowest section is under `cap` wide is no flat, for the
  reason in the first point. Pinned on a cone cut near its top.
- The bounding test clips each facet to the range `[z0 + tol,
  z1 - tol]`; a ridge 0.1 mm proud over only z `[z1 - 2.5 tol,
  z1 - 1.5 tol]` unfreezes the flat (pinned: a margin over 2.5 tol
  misses it and goes red).
- The bounding test clips each facet to the flat's axial range. A long
  facet that starts beside the flat and rises out of its plane only past
  the flat's end does not stand over the flat, and reading its whole
  vertex set dropped the flat (mkinney's nit on #7380). Clipping makes
  the test exactly the rule above, and every facet's part over the flat
  is still read. Pinned with one such facet beside a D flat; the slot,
  keyway and ridge pins still hold.
- Why `cap` and not `tol`: a STEP mesh's flat edges wander. On the
  user's oval the flat's section moves 0.06 mm along the part and is
  0.36 mm wider at one end, so a run whole within `tol` (0.01 mm) found
  nothing and the oval lost every hold (the head before this one).
  `cap` is the blend's own width; the narrowest-section rule makes the
  hold safe however wide the test is, so the test only picks the run.
- The plane tests are exact to the mesh: a facet counts as parallel to
  the axis when `|n . dir| <= 1e-9`, and the bounding test measures
  against the seed facet's own plane. A noisy mesh (per-vertex jitter
  of about 1e-6 mm breaks the first; about 1e-4 mm breaks the second,
  read by the delta review) loses its flats and keeps the radial law,
  as on the base: safe, and stated here. A plane fitted to the whole
  group with an angle tolerance would keep them; it is a later step.
- A shift moves the centre off the radial line, and a lean turns the
  pose off its base; both need their own proofs. Slice 1 keeps them
  radial.

Dropped:
- Turning every face to look away from the axis (the first head): it
  freezes the walls of slots.
- Requiring a flat to cover the whole axial range of the cut bands
  (the review's other suggestion). The axial limit above keeps the
  round sections radial and still freezes a flat that covers only
  part of the band.
- Dropping every face whose span changes along its length (the delta
  review's second option). It switched the law off on both #7169
  projects: their flats narrow over the last few mm where the part's
  end is cut at an angle (the round project's flat from x 32 to 36.6
  of 36.6).
- A span that depends on the axial station (the union of the facets
  that cover it), which would also hold a flat on a taper. It needs the
  blends and the rooms per station too; a later slice can take it.
- Reading a gap only at its midpoint (the round-3 review's suggestion).
  The section's ends move linearly across a gap, so the midpoint finds
  a groove but can miss a gap narrower at one end than at either
  station; reading both ends and every envelope vertex is exact for the
  outer edges.
- Reading every pairwise edge crossing (the round-4 head): exact too,
  but O(k^3) per gap.
- Breaking the run wherever spanning facets overlap in the plane (the
  round-4 review's other option). It would drop the flat of every
  overlapping-shell mesh; reading the crossings keeps the hold and stays
  exact.
- Holding both pieces of a flat that a groove splits. The law holds one
  run per face; the other piece keeps the radial law, as on the base.
  Two runs per face is a later step.
- Detecting flats from each pass's own stations. The walk spaces the
  stations unevenly along a flat (below), and a pass sees only part of
  a face. The mesh is read once per operation.

Cost to change later: the law is one module and one `Option` field on
`Basis` (`flats`, `None` everywhere except Rotary Flow).

### The walk reads the same law (the blend proof)

Chosen: `chord_turn_fits` (#7278) reads `tool_axis` at both ends of a
chord, so the walk splits every blend chord until its pose turn fits
`tol / 2`. `prove_path` does not change.

Why: the blend turns the pose up to twice as fast as the radial. A
chord that the radial test passes can turn the pose more than the
guard allows (pinned: a 2.5 mm chamfer beside a flat, 5.6 degrees of
radial turn, about 11 degrees of pose turn). The walk and the emitter
must read one law, or the guard refuses.

### A frozen chord reads its deviation off the chord, and frozen runs join

Chosen: on a chord whose two ends stand on one flat's frozen span,
the walk's deviation test reads the midpoint station's distance off
the chord (`chord_dev`), not off the chord's midpoint. After a flow
pass is walked, each run of frozen chords joins into one chord
(`Framed::merge_frozen`) when every station between stands on the
same flat's span and within `tol` of the joined chord, and the joined
chord's swept ball keeps the walk's own `r + tol / 2`.

Why: the pass blends its stations in `(theta, v, rho)`, so on a flat
the stations stand on the flat's offset line but unevenly spaced along
it. The midpoint read split a straight chord for its spacing alone
(18 pieces per flat on the stadium fixture). The walk also halves its
knot spans, so a flat between two round stations comes out as a few
frozen pieces (6 per flat on the stadium). Joining them gives the one
chord the issue asks for. The deviation is still the walk's `tol`, so
no accuracy is spent. Pinned: a flow line that bows 0.5 mm along the
axis over a flat stays within `1.5 tol` of its chords; the join without
its `tol` check, or the frozen deviation read as 0, straightens it to
one chord 0.5 mm off.

Dropped:
- Point-to-segment deviation for every chord. It is the truer read,
  but it moves every round program.
- Joining in the spiral, its seam crossing and the spiral ramp. They
  hold the frozen pose too (one A), but may keep a few pieces per flat.
  Slice 3 takes them with their own pins.

### The spiral's helix fit never rides an arc under a held pose

Chosen: `pass_helix` emits a fitted arc only where the flat law poses
neither end of the run; such runs go out as the walk's chords.

Why: two stations on a flat near the foot of the axis's normal stand at
one radius within the chord budget, so the fit reads them as an arc
about the axis. Under the radial law that arc always turned the pose,
so it never rode; under the held pose it did, and a 4th-axis post
refuses an arc on an indexed A ("arc on an indexed A ... posts lines
only", read on the #7169 round project). The stations ride a flat, not
a circle, so the chord is also the truer move.

### On the #7169 oval each flat crossing holds one A, in several straight pieces

Fact, not a choice: on the reporter's oval the flow line itself bows
about 0.6 mm in the flat's plane over a 37-39 mm crossing (median),
because the pass blends its guides in `(theta, v)`: a line of that
development, pushed onto a plane, is not straight. The join keeps the
walk's `tol` (0.01 mm), so a crossing stays about 12 straight G1 pieces,
all at one A. The stadium pins (ring passes, whose flow line on a flat
is straight) get one chord per flat.

Dropped (for this slice): straightening the crossing to one chord
regardless of the bow. It moves the tool off the flow line by up to
0.7 mm in the flat's plane and changes the spacing between passes. A
blend in the flat's own development (straight on a plane where the
guides are straight there) is the clean way, and it is a later slice.

### Stacked on #7278

The law plugs into `chord_turn_fits` and the `Framed` walk of #7278,
so this branch starts from #7278's head (d76813e91). #7278 stays the
radial-law safety net everywhere the law does not freeze.

### Under a radial stepdown only the last level carries the law

Context: `main` gained the radial stepdown of Rotary Flow (#7470)
while this branch was in review. A level of the ladder holds each
STATION of a pass outside its floor cylinder (`Air::hold`), then cuts
the spans that meet stock. That is right only while stations stand a
chord budget apart. The flat law joins a flat into one chord inside
`flow_pass`, before the hold: the two ends were held at the floor and
the chord between them passed under it. On the change request's probe
(the stadium bar of `flat_chord`, a round blank R 56, stepdown 4 mm)
the first level, floor 52, took the ball to radius 33.978: 18.022 mm
under its floor, where it may cut 4 mm. The part was not gouged, so
`prove_path` passed it.

Chosen: a level held outside a floor plans without the flat law
(`flow_core` leaves `Basis::flats` empty when the level states a
floor). Such a level is `main`'s own program for that floor: dense
stations, the station radial. The last level (the finishing plan) and
a program without a stepdown keep the law and the one chord per flat.

Why:
- The floor is a depth-of-cut guard. This rule keeps it by
  construction: where the law is absent nothing of this branch runs,
  so every proof of #7470 for a floored level stands as written.
- The long chord pays on the finish: one A, no blend lift, no facets
  on the flat. A roughing level leaves a stepdown of stock above the
  flat anyway.
- Pinned on the probe: each floored level stays within its chord
  budget of its floor (the worst is 0.081 mm, the same as with the law
  switched off everywhere), each of its feeds poses on the radial, and
  the last level crosses each flat in one chord under the flat's
  normal on every pass.

The chord budget of a held level is `main`'s own: two held stations
stand one pose-turn share apart (the ball's drift `r (1 - cos)` is
`tol / 2`), so their chord sags `(floor + r) (1 - cos)` under the
floor: 0.087 mm at floor 52 with the 1/4 in ball. This branch does not
change it.

Dropped:
- Hold the dense stations first, then join a frozen run only where the
  joined chord stays outside the floor (the change request's second
  rule). The chord's nearest approach to the axis is exact, so the
  floor test itself is provable. But on a floored level the held
  stations over a flat ride the floor cylinder, an arc, and only the
  outer parts of a flat that stand above the floor could join; the
  walk's swept-ball test, the retrace test and the span split would
  each need a second proof for stations joined after the hold, and the
  roughing levels would no longer be `main`'s programs. It would give
  fewer blocks on roughing levels, nothing on the finish. A possible
  follow-up, with its own pins.
- Loosening the hold (a floor tolerance for a joined chord): a guard is
  never loosened to get the chord.

### The ladder reads each move, not its ends

Chosen: `low_radius` (the lowest part radius under the last level,
which sets the number of levels) reads the nearest approach to the
axis of each cut move's ball-centre chord, exact, with the pose each
move states.

Why: the last level is planned first, with the law. Its chord across a
flat has its ends about 26 mm off the axis on the probe and its middle
at 18.7. Read at the ends, the ladder planned 8 levels, not the 10 the
part needs: the lowest floor was 28, and the finishing pass would
have cut 9.3 mm deep over the lower flat. Pinned: 10 levels on the probe, with floors
from 52 down to 20.

### What reads the pose of a pass that can carry the law

The header of `rotary_ladder` said a pose is the station radial of its
own centre. With the law that is not true over a flat and its blends.
Each place of `main` that read `station_radial` for such a pass:

- `Air::outside` (the stock test): reads `tool_axis`, the frame's own
  pose. The drift it charges, `r (1 - cos(turn / 2))`, is then the
  turn the controller really blends: none on a frozen chord (the
  radial read charged 0.28 mm on a 20 mm chord over a flat and called
  an air move a cut), and twice the radial's in a blend (the radial
  read charged 0.027 mm of 0.108 and could call a cut air). With no
  law `tool_axis` is the station radial bit for bit.
- The retrace test (`Air::is_air`): it holds only when this level's
  stations are the level above's own. The last level's stations under
  the law are not (a joined chord, a blend split for its own turn), so
  a frame that carries the law runs no retrace test: the last level
  then cuts every move that meets the blank. On the probe the ends of
  the chord across a flat stand outside the floor above while its
  middle is 1.3 mm under it; the old test would have skipped the chord
  and left the flat uncut.
- `Air::hold`: runs only on a floored level, which carries no law.
- `rotary_flow_sense` (the climb read of a pass): reads `tool_axis`,
  the pose the emitter states. Over a flat the two reads differ by
  less than a quarter turn about the axis, so the sign is the same; no
  fixture tells them apart.
- `rotary_guided_link` and `rotary_guided_pass` (Rotary Guided): their
  frames never carry the law (`flats` is set only in `flow_core`).
- The join between two levels (`rotary_flow_ladder::join`): its frame
  carries no law; it reads each level's own stated end pose, and the
  whole joined program is proved by `prove_path`.

Cost: with a qualifying flat, no lead, no lag and no shift, the last
level of a stepdown no longer skips the passes the level above already
cut at final size; it cuts them again (air moves at feed, no stock).
A retrace test that compares against the level above's real stations
would get that back; a later step.

## Takeover, 2026-12-20: the closed-ring coverage probe of `main` (#7372)

Merged onto `main` (`83aab041c`), this branch failed
`files_r f0_rotary_flow_closed_loops::closed_end_loops_without_a_repeated_vertex_cover_the_whole_wrap`:
the azimuth bins 40-130 and 220-310 degrees empty at each station.

Cause: no coverage is lost. Those bins are the stadium's two flats.
The probe of that test (added to `main` after this branch's last
refresh) counted the END point of each cutting move. The flat law
crosses each flat as one chord under one frozen pose, so a flat has
cut points at its two edges only. Read at x = 0: one feed from
(y 7.773, z -6.010) to (y -7.773, z -6.010), axis (0, 0, -1) - the tip
rides the flat 0.01 mm off it for its whole width.

Chosen: the probe reads the tip along each straight cutting move, as
`rotary_flow_sides.rs` of this PR already does. It is not weaker:
each move's end still counts; a sample on the way counts only within
0.25 mm of the bar's skin (a feed in the air adds nothing); and a new
assertion refuses any sample more than the tolerance (0.1 mm) under
the skin - read: 0.0017 mm. The bins, the stations and the "no empty
bin" rule are unchanged. Mutation: with the #7372 fix switched off
(`closes_rings` false, the notes assertion skipped) the new probe
still fails, with the twisting strip 220-310 degrees unmachined.

Dropped: emitting the walked stations over a flat again, so that an
end-point probe passes. It would undo the one chord per flat that this
slice is for, to satisfy a measurement, and would change no cut.

The quick gate on the merged tree found a second test of `main` that
this branch never met (#7397 merged after its last refresh):
`rotary_flow spiral_edges::the_lap_link_and_open_bands_are_the_programs_before_the_rings`.
It pins the digest of the Lap link's program on a stadium wall, and the
stadium has two flats, so the flat law moves that program.

Chosen: the Lap digest is read again (`0xc5065c8dd012cced` to
`0xf02ca7f3fc906eb7`), as #7278 did before, and the test now also runs
the tip and the swept-ball gouge reads on the Lap program. Evidence
that only the law moved it: with `Basis::flats` forced to none, this
merged tree still reads `0xc5065c8dd012cced`. The open band's digest
(a round wall, no flat) did not move.
