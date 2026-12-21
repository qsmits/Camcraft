## #7175 - Rotary Contour on a part that is not a shape of revolution (second slice)

**Decided.** When the whole-model revolution judge (`axis_stated::judged_any`)
refuses Rotary Contour's stated rotary line and the fit reads no revolve it
trusts (`rotary_parallel_wrap::freeform_line`, the same freeform arm as slice
1, #7328), the kind takes the stated line and plans a ring ladder
(`multiaxis::rotary_contour_rings`). A part the whole-model judge accepts
keeps today's waterline rings, byte for byte (pinned by a digest). The verify
resolver and the radial heights read the same fallback
(`rotary_stated::judged_freeform`, renamed from `judged_parallel` for both kinds), so verify turns
about the line the path turned about.

**The ring law.** At each axial station `v` one ring runs once round the
part. Each ring station `(v, theta)` is the radial ball drop onto the real
facets (`radial_drop`), pushed out along its radial until every facet keeps
the ball radius plus the chord margin (`rotary_flow_pass::ball_center`, the
law slice 1 and Rotary Guided already ship). The ring is first read on an
angular grid no coarser than half a ball radius at the largest ball-centre
radius, then chorded by the shared swept-ball walk (`rotary_flow_pass::Walk`):
a chord is kept only when its midpoint station stands within the margin of
it and its swept ball keeps `r + margin / 2` off the part. It is slice 1's
kernel turned 90 degrees: the pass runs round the axis at one station instead
of along it at one angle. `rotary_flow_guard::prove_path` then proves every
emitted move against every facet, unchanged. A move it cannot prove refuses
the program by name.

**Where a ring stops.** A ring is split, and the gap left uncut and named in
a note, where a grid station:
- meets no facet within the ball radius (air);
- would put the ball across the rotation axis (the part is thinner than the
  ball there);
- cannot be pushed clear within the push-out's corridor (five ball radii):
  its radial runs along a face, as past the oval's slanted mitered tip once
  the rings reach beyond the ends. Rotary Guided refuses such a station; the
  rings leave it, since nothing is cut there;
- touches the part at or above the ball's equator about its radial (the
  Guided kernel's contact guard: the flank there would be cut by the ball's
  side or the shank);
- would bring the tool's stated shank or holder within 0.5 mm of the part
  (the body stop, below);
- or jumps in radius by more than the ball radius from its neighbour (a wall
  across the ring).

A grid span whose walk reads a station of those kinds between its two ends,
or whose walked centres jump past the ball radius, is left uncut the same
way. Each kept stretch is proved; nothing is cut across a gap. A gap is a
span the radial ball cannot finish, left as stock for another operation, not
a guard turned off. A stretch of one station is dropped and counted.

**Naming the rest.** The finish verify does not report a missing pass (its
scope law, `sim/src/verify/finish.rs`: no untouched columns, no missing-pass
gaps), so a ring stop is named only by the kernel's note. The note
(`rotary_contour_rest`) lists each kind of stop with its count, the axial
stations it spans, and its depth: the deepest stated stock standing over the
part at those stations, read by the same radial ball drop on the stock as on
the part (an upper bound: the raw blank, not a rest model). With the stock
taken from the model (a finish pass) the note says that no stated stock stands
over the part there. The counts are of ring stations and spans, not of gaps.
Stations that met air are counted apart: nothing is there to cut.

**The body stop.** The swept-ball proof reads the ball. The shank of a ball
nose no wider than the ball stays inside the clear balls on the radial (the
radial drop's own argument), but a wider shank or the holder does not. On
the user's oval the first run, without the stop, planned rings onto the
mitered end faces near the axis, and the verify blocked the post: the holder
reached the part (950 moves) and the shank swept through it mid-turn (16
moves). So each ring station reads the tool's stated shank and holder as
cylinders on its radial (each read as the capsule round its axis, a
superset) and is a gap where one comes within 0.5 mm of any facet. With it the
oval posts with no warning.

The stop is a planner rule, not the proof. The kernel reads the body at every
grid station, at the walk's sub-stations, and on every radial lift and plunge
(the retract out to the retract or clearance cylinder and the plunge back in
along the same radial: the body sweeps along its own axis there, so the read
is one capsule from the station out past the cylinder). A lift or plunge that
would carry the body within the margin refuses the program by name. The
kernel does not read the body along a chord's interior or on an index over
the retract cylinder. Those, and every posted move again, are judged by the
app verify's radial field (`sim/src/verify/rotary.rs`): it replays each move
with the controller's pose blend, and a band below the standing material is a
`ShankHit`, a rapid below it is `RapidInStock`, an off-diagonal sweep is a
`SweepHit`; each blocks the post. That proof is sampled at the field's cell
size, the same proof every rotary kind relies on.

**The ends.** A free end's flank is reached by balls centred past it, so the
rings run from one ball radius before the model's first station to one past
its last. At a held end (the stock goes on past it by more than two ball
radii plus the tolerance, Rotary Guided's reading) the rings stop at the
end's plane and a note names it. Without this an ellipsoid's steep ends kept
0.22 mm of stock and no note said so (pinned).

**The A wrap.** A ring with no gap is closed: it starts and ends at the seam
angle (the frame's angle 0 about the stated line, said in the note), and the
A axis turns one whole turn the same way round. Every closed ring starts at
the same seam, so the link to the next ring is a straight axial move on the
retract cylinder with no index: A keeps counting on (continuous A), it never
unwinds between rings. A split ring is cut as its stretches, each linked
over the retract cylinder the short way round (the shared emitter's index
law). All rings run one way, climb or conventional as stated (the #6288
sense law, read with the rings advancing along the axis).

**The A wind-up.** Continuous A winds one way. The post writes A
cumulatively (the short way from the held angle), and a machine that states
an A travel refuses by name once A passes it; the microARC 4 states none. On
the user's oval the 125 closed rings wind at least 45,000 degrees of A one
way. At the microARC's stated A rate (360 degrees a minute) the post's G93
time law makes each closed ring at least one minute, about two hours of A
time, and the next operation, which restates A within one turn after its Z
retract, unwinds about 125 turns at the A rapid. The ladder note states the
turns, so the cycle-time cost is visible. Alternating the ring direction
(zigzag) would wind A back and forth, but every other ring would then cut
conventional against a stated climb (or the reverse): the #6288 sense law
states one sense for the whole operation, and a mixed sense is the user's
choice, not a default. It needs its own setting and pin: a follow-up, not
this slice.

**The stepover along the axis.** The default is the scallop law at the
tolerance less the chord margin, as slice 1's (the stations stand that margin
off the part). The spacing is held on the pushed-out ball centres: from ring
`v`, the next ring is the farthest station within one stepover along the
axis whose centres stand at most one stepover from ring `v`'s at every grid
angle where both are solid. Where the ground slopes along the axis (a miter,
a taper) the rings close up. The search halves the axial step at most three
times; where even an eighth of the stepover cannot hold it (a face nearly
square to the axis), the ring is taken there and the note names the axial
stations: the rings leave more than the tolerance on that face. The same-angle
distance is never below the true distance between the two rings, so the law
errs on the side of more rings.

**What it reads, and what it refuses by name (later slices).**
- The clearance and retract heights read as for slice 1: tip radii about the
  axis.
- A radial band (top or bottom radius) is refused by name.
- Picked faces are refused by name, before any ring is planned
  (`rotary_picks`: "Rotary Contour cannot yet keep to picked faces"; pinned).
  The picked-faces refusal of the wrap arm (`rotary_stated::wrap_picks`, from
  #7328) is reached by Rotary Parallel only.
- "Do not touch" items (#7407, main's #7493) are refused by name, as on a
  round part: Rotary Contour is not a kind that honours them
  (`do_not_touch_unsupported`: "... clear it on Rotary Contour"), at the
  command and again at the generate, before any ring is planned. The ring
  ladder does not read them, so they are never silently cut through. Pinned by
  `rotary_contour_refuses_do_not_touch_by_name_on_a_part_that_is_not_round`.
  Keeping the rings clear of an item (as the wrap passes do through
  `rotary_guided_avoiding`) is a later slice.
- A ladder that would need more than 4096 rings is refused by name before it
  is planned (the span over the stepover is a lower bound on the rings).
- Lead or lag is refused by name: the pose is radial only.
- The axial window (top and bottom) is not read: the rings cover the model's
  whole axial span, as slice 1's passes do. The note states the span.
- On a machine whose C is the spindle, the rings are not rewound
  (`Unwind::NoProof`): the Contour unwind proof reads links over the axial
  plane, and the rings link on the retract cylinder.
- No in-cut link between rings (each ring is a Lift link), no G93 feed.
- Rotary Offset keeps the whole-model judge and its refusal.

**The off-centre note.** The same law and words as slice 1, now shared
(`rotary_parallel_wrap::off_centre_note` takes the kind's name).

**The refusal's words.** `axis_stated::refused` no longer says that 4-axis
work on a part that is not turned "is not supported yet (#2772)": Rotary
Contour and Rotary Parallel now finish such a part on a stated line. The
words still name what stays refused (Rotary Offset, and a part whose faces
all face one point the line misses), and the 5-Axis kinds. The free fit's
own words (no stated line at all, `axis::fit`) are unchanged.

**The screw rotor (#2772).** On a stated A it is no trusted revolve, so
Rotary Contour plans rings on it too (44 closed rings in the test). It is not
posted: the verify names a 2.2 mm rest and blocks the post, and it finds no
gouge, the same reading as slice 1's passes. The pin asserts both kinds that
way, and that the blocking rest warning exists.

**Dropped.**
- Reusing the Rotary Guided kernel with a ring guide: its passes are
  translates in angle along the axis (`theta = phi(v) + theta_k`), so a pass
  at one axial station is a guide of zero lead, which its steepness law
  refuses by design. The ring ladder reuses its parts instead (the station
  oracle, the walk, the contact guard, the emitter, the proof).
- Refusing the program at a ring gap (as Rotary Guided does for a jump or an
  equator contact): the user's oval has mitered ends, where a ring crosses
  from the wall onto the end face, and the first run was refused there at an
  equator contact between two grid stations. Stopping the stretch and naming
  the gap is the same law as the Guided steep-end stop (#7176, PR #7215), and
  every cut move stays proved.
- Leaving the shank and holder to the verify alone: safe (it blocked the
  post), but the user's part could not be posted at all.
- A helical ladder (one continuous spiral instead of rings): fewer links,
  but its seam and its stepover law are another slice's design.
- An in-cut step between closed rings: fewer retracts, but a new link to
  prove; the Lift link is already proved.

**Performance.** On the user's oval, generation and verify take 295 s
(release CLI): generation about 68 s, the app verify about 227 s (77%, about
3 ms a move over 72,186 moves; the shared rotary radial field, which this
slice does not change), and the post 39 s. A later verify speed-up has this
as its baseline.

**Cost to change later.** The ring ladder is one module; its axial window,
an in-cut ring link and a spiral are parameters of the same oracle.
