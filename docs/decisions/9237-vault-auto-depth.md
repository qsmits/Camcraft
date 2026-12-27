## #9237 - Circular vault, Pass start Auto: step the core the outer ring left

**What was decided.** With Pass start Auto, an inner vault ring still cuts the
floor of its outer neighbor as one of its levels. It no longer opens on that
floor. From Top Z down to that floor it takes the same stepdown ladder as the
rest of the ring, then the ladder it already cut from the floor to its own
band. Each helix of an Auto vault (the entry, the transition, and one that
stands in for a different entry) drops at most one stepdown per turn: `approach.helix_pitch` and `links.helix_pitch` are capped at the
stepdown, and a steeper `helix_angle` is cleared so the angle cannot ignore
the cap. A pitch the user already set finer than the stepdown stays. A Helix
whose diameter is at most the stepover keeps its arc. A wider Helix would
cross the next ring, because every ring now enters near Top Z. A tool that
cuts at its centre is fed straight down, and the path says so. A tool that
does not cut at its centre is refused by name and posts no path: that
plunge would enter standing stock. Plunge
and Ramp read the stepped ladder. A saved Auto vault reads Stale once. A
flat Circular, and a vault with Pass start Inside or Outside, keep their
stamps, their pitches and their ladders.

**Why.** The outer ring's floor is the stock only at the outer side of the
inner tool. The core inside that floor still stands at Top Z. Opening on the
floor feeds through that core: 4.32 mm at the R7 ring and 7.68 mm at the R3
ring of the reported job (R20, D10, stepover 4, Top Z 20, Bottom Z 8), at a
2, 3 or 4 mm stepdown. After that ladder, the posted Helix of radius 4 still
bit 3.971 mm at stock radius 19.160 (tool center 14.217, Z 14.867, stock
there still at 18.839). That point is the rim the skipped outer ring never
stepped, and it is below the bowl (about 19.02). The default entry pitch is
0, which means one turn drops two helix radii (8 mm at radius 4). The same
XY is visited once per turn, so the bite is that drop. The entry helix reads
`Approach::entry_pitch`, not `links.helix_pitch` (that field is the
transition). Capping the entry pitch at one stepdown caps the bite. The end
of each ring is still its own band floor, so the bowl is the same shape.

**Dropped.**

- Giving Auto the full ladder that Pass start Outside already uses. That
  drops the opening plane when it is off the step grid. The opening plane
  stays a level.
- Refusing the job, or only naming the depth in a note, when the opening
  bite can be stepped. A posted path that is still too deep would remain
  wrong output. This is not the wide helix of a tool that cannot cut at
  its centre: that plunge is refused by name.
- Refusing an Arc entry with stock above Top Z by name. The steps below make
  the same job correct, and they repair the other three entries too.
- Forcing a Ramp transition where the user chose a Helix after a Ramp entry.
  It would replace a choice that can be flown correctly.
- A flat circle outward of the ring, at an inner ring's level. The bowl at
  the rim is Top Z, so that circle would gouge it.
- A flat circle inward, at `rho - helix radius`, between levels. It did
  not change the rim bite. The pitch cap keeps a helix that fits the gap
  to one stepdown, because the same XY is visited once per turn.
- Keeping a helix wider than the stepover on that ladder. On the reported
  helix of radius 4 the arcs of two rings cross above Top Z (feed moves
  at about (7, 0, 21) and (3, 0, 21.5)). A centre-cutting tool plunges,
  and the path says so. A tool that does not cut at its centre is refused
  by name (`entry refused: the tool is not centre-cutting`). The smallest
  stepover that still holds the helix is its diameter.
- Leaving the helix where the planner put it (`Cert::Region`, the disk of
  the first ring). See "The helix stays in its ring".

**Stock above Top Z.** That stock also stands on the core inside the outer
ring. Each inner ring now steps down from the top of the material, as Pass
start Outside and Inside do. Before, its first level met the extra stock and
one stepdown at once (5 mm with 3 mm of extra stock and a 2 mm stepdown). The
checks stopped the Arc jobs of this group, and the steps to Top Z alone let
them post. The rim ring takes the same steps: it cut the extra stock in one
pass, up to 6 mm deep in a sweep, and some of those jobs did not post before.
No cut of an Auto vault is deeper than one stepdown now. The entries, the
retract plane and the clearance check read the top of the stock, as Pass start
Outside and Inside do: a clearance plane inside that stock is refused by name.
The `Carried stock` note of an Auto vault names the first step, not the whole
extra stock.

**A helix under the first level starts over the core.** A Ramp entry sets the
plunge height to 0.1 mm (#1807). A Helix transition read the same value, so it
started just over the floor of its own ring, and the core inside that ring
stood up to one first level higher: 3.7 mm deep at a 3 mm stepdown. The same
helix stands in for a Plunge transition when the tool is not centre-cutting.
The plunge height under the first level of a ring is now at least one
stepdown plus 0.1 mm for these transitions. The Ramp entry keeps its 0.1 mm.

**Keep down lifts for such a transition.** With the Keep down level link that
helix had no lift: it started on the floor of the level above, and its first
turn was already in the core, up to 4.7 mm deep at a 4 mm stepdown. The old
path was deeper in most of these jobs (up to 7.7 mm), but the checks stopped
four of them. These transitions now lift to the retract plane, and the path
says so. A Ramp transition walks along its ring and stays down. Dropped: to
refuse these jobs by name, because the lift makes them correct.

**The helix stays in its ring.** An Auto vault now has the `Cert::RingDisk`
and the crossing check that a set Pass start has. Before, the room of each
helix was the disk of the first ring. The orbit of an inner ring went to the
outer side, where the bowl is higher, and cut below it: 1.193 mm in the
reported job (helix radius 1), 2.695 mm at radius 2, 5.988 mm at radius 4,
and the jobs posted. The generator before this change does the same, but it
did not post radius 2, and with the depth repaired that job posted. A Ramp
that is too short for its ring, with a tool that does not cut at its centre,
got such a helix too (stepover 4.99, helix radius 4: 2.967 mm deep). No helix
fits in that ring, so the job is refused by name. In a sweep of 528 jobs
(entry, Helix transition or none, stepdown 2, 3 and 4, two stepovers, two
centers, two tools), no path that posts goes below the bowl.

**Jobs that post now and did not before: 26 of the 528.** The checks refused
the old path of each one: its feeds crossed at a shared depth, or a rapid went
through stock. Those checks did not change, and they pass the new path. Each
new path is one stepdown deep and does not go below the bowl.

**With #9231.** An Auto vault now closes its helix turns as #9231 does. It
takes the salt of #9237 only, so no operation takes the salts of both.

**Stricter than one reading.** A pre-read of the head before the refusal
measured the wide Helix of a tool that does not cut at its centre: it ramped
along the first cut, at one stepdown. The refusal is the safe side. To post
that job again, or to fly the wide helix in its ring, is a separate change
with its own proof.

**Cost to change later.** `steps_down_to` in `circular_levels.rs`, the
pitch cap in `vault_links` there, and the Auto vault salt. Putting the inner
rings back on the opening plane is deleting that call and the cap.
