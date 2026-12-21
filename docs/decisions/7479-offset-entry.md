## #7479 - Rotary Offset: level entry read at the level's radius, and a lead-out arc at the level end (slice B)

Slice A of #7479 (Rotary Parallel and Rotary Contour tangential leads) is
a separate PR. This file is slice B only: Rotary Offset.

### What was found first

The entry option is not missing. Rotary Offset already carries the 3D
Pocket's entry family. `OpParams::RotaryOffset` has `entry` (Plunge,
Ramp, Helix, Arc), `helix_radius` and `links.approach` (ramp angle,
helix angle and pitch, arc radius). The Lead in / Lead out tab shows them
(`lead_page::leads_tab`, tag `ro`). The project file writes them, and the
MCP `add_operation` / `edit_operation` params patch reads them through
the same DTO. The wrap ladder (`machining3d::pocket3d_air_split`) runs
each arm in wrap space under the 3D Pocket's own descent law
(`machining3d::descent`). A probe on the stepped bar under a 4 mm stock
bar, for Zigzag, Offset rings, Waterline and Adaptive, gave:

- Plunge: one straight radial dive into new stock at each level start.
- Ramp, Helix: no straight dive into new stock at any level start.
- Arc: a dive where the arc's lead room is blocked, named.

So this PR does not add a second entry law. It keeps the pocket's and
fixes what is wrong or missing about it on the wrap:

1. **The angles are read at the stock's radius, not at the level's.**
   The developed sheet measures `s` as arc length on `rho_ref`, the
   stock's outer radius. At a level whose tool tip stands on radius
   `rho`, one developed millimetre along `s` is `k = rho / rho_ref` true
   millimetres at the tip. A ramp stated at 3 degrees then descends at
   up to `atan(tan 3 / k)` at the tip: steeper than stated, which is the
   unsafe side.
2. **The fallback notes do not name the level.** They name developed
   `(s, v)` coordinates once per path (`note_once`), so the levels that
   fell back are not readable.
3. **There is no lead-out at the level end.** Every level ends in a
   straight radial lift.
4. **No pin** says that a level start with Ramp or Helix does not plunge
   into stock, and the guide still says "Entry: Plunge, down the radial".

### What was decided

- **Level-radius law (`machining3d::developed_entry`).** On the wrap
  only (the ladder is handed the wrap's `seam`, whose period is
  `2 pi rho_ref`), and only when an entry other than Plunge is asked,
  each level's params are mapped before its descent:
  - The angles are true at the tool TIP. The pose is radial, so the
    ball centre stands one radius farther out than the tip and moves
    around the bar `(rho + r) / rho` times as far: mapped at the tip, the
    centre is shallower still. (The first cut of this PR mapped at the
    ball centre, `k = (rho + r) / rho_ref`; the tip then ran up to
    `(rho + r) / rho` times steeper than stated, 2 to 5 times on a deep
    level of a small bar. Our pre-review caught it.)
  - The ramp angle (the entry's and the transition's): `tan a' = k tan a`,
    with `k = z / rho_ref` at the level's own plane `z` (the tip radius
    the ramp reaches), clamped to `[1e-6, 1]`. A run along `s` is `k`
    times its developed length at the tip, and a run along the axis is
    not shrunk. So the true slope is never steeper than stated. `k` is
    capped at 1, so an air level outside `rho_ref` never steepens an
    axial run. The floor at 1e-6 keeps a level at the axis (where any
    turn is a plunge) from reading the stated angle: it gets a near-flat
    one, which no zig-zag or helix fits, so it falls back, named.
  - A Ramp with no stated angle (the entry's ramp angle `0`, one
    straight chord) zig-zags at the ladder's ramp angle (the Level to
    level ramp angle, 3 degrees by default) on the wrap. A chord from the
    last level's end can be nearly vertical, and that is a plunge in all
    but name.
  - The helix angle, when stated: `tan a' = k tan a`, like the ramp. A
    developed circle of radius `h` is a world ellipse with semi-axes `h`
    (axial) and `h k` (around), and the helix falls uniformly in
    developed length, so where it runs around the bar its world slope is
    `tan a' / k`. Mapped by `k`, it is never steeper anywhere on the
    turn. (The first cut of this PR mapped by `(1 + k) / 2`, from the
    ellipse's perimeter bound. That held only the average slope over a
    turn; around the bar the helix ran up to `(1 + k) / 2k` times steeper
    than stated. Our pre-review caught it.) A stated pitch, and the
    default law (one helix diameter of drop per turn), are drops per
    turn, not angles, and keep their value.
  - With Entry Plunge (no entry asked) nothing is mapped, so a Keep
    down level link's ramp along a contour ring keeps the stated Level
    to level ramp angle on the sheet, as today. The tab says so.
  - Pinned on the posed program: on two bars (`k` from 0.33 to 0.83),
    for Ramp and Helix at 3 and 6 degrees, no descent runs steeper at the
    tool tip than stated; and the same on the wrapped catalog case
    (heavy lane).
  - The developed geometry is still proved by the pocket's own laws (the
    superset law: the run lies in this level's cutter-centre area, which
    every level above has cleared; the ramp, arc and helix do not cross
    an earlier cut). Nothing is loosened.
- **Level-named notes.** On the wrap with an entry asked, each note that
  a level's descent states is prefixed `level R <radius>:`. Because the
  prefixed text no longer matches, a later level that falls back for the
  same reason says so again, with its own radius. A small
  `PathBuilder::tag_notes_since` (a child module of `cl::path`) does the
  prefixing.
- **Lead-out arc (`machining3d::level_exit`), new Approach flag
  `level_exit_arc`.** Off by default (today's straight lift). On, after a
  level's last pass, a quarter arc rises tangent to the last cut, in the
  vertical plane of that cut. It is planned as the mirror of the arc
  entry (`entry_arc::arc_lead_swept` toward the reversed direction, fan
  reversed), so it is proved by the arc entry's own law: its whole run
  lies in this level's cutter-centre area (`chord_clears`). That area is
  clear of the model at every height above the level, and the level's
  passes have cut the stock over it. The radius is the arc radius (the
  tool diameter when unset), halved up to twice. The arc's top stays at
  or under the clearance plane and the retract plane. It is not run on
  a Keep down level link (the next level then feeds on from the end, and
  a rise would only be fed back down), on a lifted shell (no proof), or
  when the last move is not a cut on the level's plane. An arc that does
  not fit leaves the straight lift, and the note names the level and the
  reason.
- **World proof (`multiaxis::rotary_offset_entry`).** With an entry or
  the lead-out on, every cut move of the posed program that leaves its
  level is read: each descent, each lead-out, each stand-in dive, each
  restart. A move is left unread only when it,
  with every move since the last read one, keeps its ball centre within
  1e-6 mm of one radius: on its level, the ladder's own cut. (The first cut skipped every move that
  changed radius by 1e-6 mm or less on its own, so a long flat tail leg,
  split by the wrap exit into thousands of pieces, could go unread.) Each
  read move:
  - stays at or under the clearance radius the rapids ride on;
  - keeps the ball centre at least one ball radius off every model facet,
    by the Rotary Flow guard's exact segment distance
    (`rotary_flow_guard::seg_clearance`), with the guard's allowance
    (`TOUCH`) and its axis-drift bound added;
  - keeps the tool column off every model facet as well: the REAL tool
    above the ball, along the pose it holds, read off the same assembly
    the application's verify sweeps (`verify::Cutter::of(..).with_body(..)`,
    via `multiaxis::ToolColumn::of_cutter`). Up to the flute length it is
    the ball's radius; above, the shank - a necked tool's drawn neck bands
    (#852) where it has them, else `shank_d / 2`; from the flute plus the
    shank length up, a modelled tool body's bands (#835) where the job
    has one, else the stated holder (`holder_d / 2`). The topmost band
    runs on, so the spindle side is read as at least that wide. A tool
    with no flute length reads no band narrower than its ball (its shank
    would otherwise start at the ball centre). The column is read along
    the pose as far as it could reach the part: to the part's bounding
    sphere plus the band's radius. (The second cut read it only out to
    the clearance radius's distance, `clear - low`: right for a radial
    pose, short for one a lead or a lag tilts. At 45 degrees a speck on
    the tool's own line 20 mm above the end centre, inside the
    clearance radius, went unread; it is now a pin.) (The first cut took the column at the ball's radius, as
    #6762's Guided leads did. A catalog BN-0300, a 3 mm ball on a 4 mm
    shank, then passed an overhang 1.75 mm off the column above its
    flutes, which the shank meets; that overhang is now a pin.) Only the
    application's call (`rotary_offset_stated_tool`) states the tool. A
    library caller that names none (`rotary_offset_stated` and the rest)
    is read with a ball-wide column. Each band is swept along the move as
    a ruled quad between its two ends. Read as its two triangles, every
    point of the quad is within `|T| / 4` of them (`T = q0 - q1 + q2 -
    q3`), and the pose blend adds its drift at the slice's top. A slice
    that fails only by those allowances is read again in halves: along
    the column first, then along the move, within 512 reads. (On the STEP
    drum a helix's column stood 0.00005 mm clear of the pocket wall,
    while the allowances came to 0.001 mm. With a lead or a lag the
    second cut read the band at the ball with the drift of its top: on the
    stepped shaft a plunge whose pose turned 2 degrees had its ball
    0.00000009 mm clear of its floor, and the column at the ball read
    0.000001 mm inside, so every entry, and then the plunge, was refused.
    Halved finer - along the column, so the slice at the ball carries
    little more than the ball's own drift, and along the move - the
    margins resolve; the old depth of 8 splits (9 reads) still fails the
    pin, 32 reads pass it, and 512 is the budget. Pinned on a 4 mm and a 10 mm bar with a 2 and a 20 degree lead
    and lag, Ramp, Helix and the lead-out, with the ball-wide column and
    the catalog BN-0600, and on the wrapped case at 10 degrees.)
    Limits: the column is the stated or modelled tool; it is not read
    against the stock, and a library caller names no tool.

  The move is read on sub-chords. Each sub-chord is exact at its joints
  (the tip on the line, and the pose is the controller's blend there,
  `pose_at`), and each carries at most 1e-8 mm of drift. Read over a
  whole chord, the drift bound is direction-blind: on the stepped shaft
  it refused a ramp whose ball stood 1.0000026 mm from the end face that
  the ladder erodes to, while the pose turned only about the axis. Read
  finer, the same law holds that ramp, and it still refuses a ball inside
  its radius. A unit pin turns the pose along the move and puts the wall
  near its far end only, so a read of the first sub-chord alone fails it.

  The chord allowance. The wrap exit lays every wrap line as chords of
  the circle about the axis, each within `ARC_FIT_TOL` (0.01 mm) of
  sagitta, and every cut of the ladder carries that. A ramp landing on a
  level whose floor the ball rests on (no stock to leave) dips by its
  chord's sagitta like the cut after it. So a read move is allowed its
  own chord's sagitta, `rc (1 - cos(dtheta / 2))`, and never more than
  `ARC_FIT_TOL`. The allowance is flat along the move (the chord's dip
  is greatest at its middle, nil at its ends), so the move is proved to
  within the chord tolerance, no tighter. A move that keeps its azimuth is allowed nothing. On a
  6 mm bar over the stepped shaft, without it, a ramp landing on the
  R2 floor was refused at 0.000019 mm.

  If any move fails, the whole ladder runs again with Plunge and the
  straight lift, today's program, and that program is read by the same
  proof. It is posted with a note naming the level radius, the move and
  the reason. If it fails as well, the operation is refused, naming both
  reasons: a program this proof refused is never posted under a note
  that reads as a cure. (Pinned with a stand-in ladder whose entry
  program fails and whose plunge program passes, and one where both
  fail.)

  Rapids are not read. A rapid lifts radially from where the last cut
  left the ball, so any touch there is that cut's (on the STEP drum the
  level's own chord stands 0.007 mm inside the ball radius, and a read
  lift refused the plunge program today posts); it rides the clearance
  cylinder; or it drops to the plunge height above the next descent's
  start (`descent_retry::rapid_to_descent`), on a plane the level above
  cleared or at the stock top. That is the ladder's own law, which an
  entry does not change. `plunge_solid::audit_bar` does not read rapids
  either: it judges the posted program's plunges into the bar, for a tool
  that does not cut at its centre. The rapids are read after generation,
  as for every rotary kind: `operation::rotary_law::rotary_into` calls
  `verify::rotary_hits` (`generate.rs`), which sweeps every rapid with
  the full assembly against the stock and the part and warns
  `RapidInStock`. A hit there is a warning, not a refusal.

  The proof is against the model, because the stock is what an entry
  cuts.
- **Off is bit-identical.** Off is Entry Plunge, no Level to level entry
  other than Plunge, and Level end Lift, which is every saved Rotary
  Offset. Then the mapping, the note prefix, the world proof and the
  lead-out are all skipped, and no number is multiplied by 1.0. Pinned:
  the goldens and `examples/catalog/multiaxis/wrapped` are unchanged, and
  a test compares the program with the option off against today's.
- **Surfaces.** The Lead in / Lead out tab of Rotary Offset gains a
  "Level end" row (Straight lift, Arc) and a line that says the angles
  are read at each level's radius. The project file writes
  `links.approach.level_exit_arc` only when it is on, so old projects
  resave byte for byte. MCP `add_operation` / `edit_operation` set it
  through the same params patch. The guide's Rotary Offset table names
  the entry types, the level end and the fallback. The door refuses
  `level_exit_arc` on every other kind by name, because no other ladder
  reads it.

### Seam, Adaptive and continuous A

- **Seam.** The developed cover is two laps long. A helix or ramp near
  the middle of the cover crosses the seam inside the copy and maps to
  one continuous world motion. Near a cover end, the level's
  cutter-centre area stops at the cover's rectangle, so a helix or
  lead-out that would run off it is not proved and falls back, named.
- **Adaptive.** The HSM planner's own seam refusal (`hsm::Seam`) is
  untouched. Its levels keep their own entry (the bore it spirals out
  of), and its fallbacks to Offset rings keep their own notes. The
  level-radius mapping reads the same params, so an Adaptive level's
  helix is held to the stated angle at its tip radius as well, by the
  same `tan a' = k tan a` law.
- **Continuous A (two laps for each level).** A level's passes cover the
  two-lap cover, and the entry is made once for each level, at its first
  pass. The lead-out is made once, after its last pass. Neither adds a
  lap. The spindle-C stamp (`rotary_gate::stamp_spindle_c`) reads the
  posed program as before.

### Dropped

- **A second, rotary-only entry law** (ramp or helix built on the posed
  path). The pocket's law already proves each arm in wrap space and
  names every substitution. A second law would duplicate it and drift
  from it.
- **Per-level helix radius scaling** (a world circle at each level).
  A world circle is an ellipse in the developed sheet, and the pocket's
  helix law and its disc proof are circles. The world ellipse is
  narrower than the proved developed disc, never wider.
- **Proving every move of the program in the world.** The cut moves on
  a level are the ladder's, unchanged by this option. Proving them here
  would refuse programs that ship today for reasons outside this issue.
  Their shank exposure (a radial shank beside a wall that is not radial)
  is today's, and it is not closed here.

### Behaviour change for saved projects

A saved Rotary Offset with Ramp, Helix or Arc now has its angles mapped
(never steeper than before), and its program is read by the world proof.
If one move anywhere fails, the WHOLE program comes back as today's
plunge at every level, with a note; that is a whole-program swap, not
per level. With a tool that does not cut at its centre, `audit_bar` may
then refuse that program where the file generated before. The wrapped
catalog case plunges, so its green says nothing about Ramp or Helix; a
heavy-lane test runs both on it.

### Cost to change later

The level-radius law is one function of the level's params
(`developed_entry::level_params`). A finer law (per-direction ramp
scaling) replaces it alone. The lead-out is one call at the end of a
level in the shared ladder, so the 3D Pocket could open it by lifting
the door's refusal, with its own pins.
