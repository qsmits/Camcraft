## #7343 - The swept-ball guard charges a chord of a turning blend its true sub-chord drift

**Decided.** `prove_path` (`rotary_flow_guard.rs`) keeps today's drift
`r·(1 − cos(Δ/2))` for a whole move (one chord, or a pose that holds). A chord
`[t0, t1]` of a multi-chord move whose pose turns is charged
`piece_drift = max(today, min(split, curvature))` (`rotary_flow_guard_sweep.rs`).
For the same chord, the arc's own term moves from the sagitta to the
same-fraction interpolation form `radius·step²/8`. Both changes only ever raise
the demand, and both are sound. Nothing else in the guard, the planner or the
walk changes.

**Why.** The guard's model of the machine: the tip runs the move, the pose is
the normalised linear blend `N(u) = L(u)/|L(u)|`, with `L(u) = p0 + u·(p1 − p0)`
over the whole move, and the ball centre is `c(u) = tip(u) + r·N(u)`. The guard
proves the segment between the read ends `c(t0)` and `c(t1)` clear by the ball
radius plus a bound on how far `c(u)` leaves that segment. Write `s` for the
piece fraction. Then `|c(u) − P(s)|`, with `P(s)` the segment point at the same
fraction, is at most `|tip(u) − chord(s)| + r·|N(u) − lerp_s(N(t0), N(t1))|`.
That covers the distance from `c(u)` to the segment.

- **Whole move.** `L(u)` is itself the lerp of the end poses, so
  `N − L = L·(1/|L| − 1)`. This lies along `L` and has length `1 − |L| ≤ 1 − cos(θ/2)`.
  Today's law is exact.
- **One piece.** `|L(t0)| ≠ |L(t1)|`, so the pose parameter and the piece
  parameter drift apart. The pose runs ahead or behind along the chord
  direction. Today's law does not count that component.

**Split bound (exact algebra).** Let `a, b` be the piece's end poses and
`ρ0, ρ1` the lengths of `L(t0)` and `L(t1)`. On the piece,
`L = (1 − s)·ρ0·a + s·ρ1·b`, so `N = Lw/|Lw|` with `Lw = w·a + (1 − w)·b` and
`w = (1 − s)·ρ0 / ((1 − s)·ρ0 + s·ρ1)`. Then
`N − lerp_s = (Lw/|Lw| − Lw) + (w − (1 − s))·(a − b)`.
- The first term is at most `1 − cos(Δ/2)`, where Δ is the angle between a and b
  (today's drift).
- In the second, `|a − b| = 2·sin(Δ/2)` and
  `|w − (1 − s)| = s(1 − s)·|ρ0 − ρ1| / ((1 − s)·ρ0 + s·ρ1) ≤ |ρ0 − ρ1| / (4·min ρ)`.

So `split = r·(1 − cos(Δ/2)) + r·sin(Δ/2)·|ρ0 − ρ1| / (2·min ρ)`.

**Curvature bound.** In the blend line's own frame, `L = (t, h)` with
`t = |p1 − p0|·(u − u*)`, `N = (cos φ, sin φ)` and `|N_tt|² = φ_tt² + φ_t⁴`.
With `φ_t = −h/ρ²` and `φ_tt = 2ht/ρ⁴`, this gives
`|N_tt|²·ρ⁴ = (1 − x)(1 + 3x)`, where `x = t²/ρ²` lies in [0, 1].
- That product is greatest at `x = 1/3`, where it is `4/3`. So
  `|N''| ≤ (2/√3)·|p1 − p0|²/|L|²`. `nbound.py` reaches the sup 1.1547 numerically.
- The vector interpolation error is `|f − lerp| ≤ h²/8 · sup|f''|`: the Green's
  function is non-negative and integrates to `s(1 − s)·h²/2`.
- `|L|²` is convex in u. Its least value on the piece is at the origin's foot on
  the blend line, clamped to the piece.

So `curvature = r·h²/8·(2/√3)·|p1 − p0|² / min_piece|L|²`. With uniform pieces
`h = 1/k`, `|p1 − p0| = 2·sin(θ/2)` and `|L| ≥ cos(θ/2)`, which gives
`0.577·r·tan²(θ/2)/k²`, the form in the scoping note. Both bounds are sound, so
their minimum is sound. Taking the max with today's drift means the guard never
demands less than it did.

**Arc term for a turning arc.** The arc's sagitta is the geometric distance from
arc to chord. A same-fraction read also carries the along-chord lag of the arc
point. The arc's `|p''| ≤ hypot(radius, 2|dr|/sweep)` per unit sweep gives
`radius·step²/8`. That is the same law `arc_chords` already uses to place its
chords, and it is never below the sagitta, because `1 − cos x ≤ x²/2`. A move
that holds its pose keeps the sagitta: there the centre path is the tip path
shifted, and the geometric read is exact.

**Counter-example (pinned).** A 1/4 in ball (r = 3.175) runs a 40 mm XY arc of
radius 100 m, which makes 4 chords at a budget of 1.3e-4. The pose turns 30°
off UP; move 643 of the oval turns 29.9°. On chord 4, at u ≈ 0.875, the
densely sampled centre stands 0.007164 mm off its proof segment. Today's demand
is 0.006563 + 0.000125 = 0.006688 mm, which is 0.48 µm short. A facet set
0.24 µm inside that gap passes today's per-chord reads, and the sampled sweep
enters it. The new law demands 0.008081 + 0.000125 for that chord and refuses
the move. Pin: `a_turning_arc_chord_past_its_end_pose_drift_is_refused`.

**Tightness against today** (largest ratio over the pieces of uniform k-piece
blends; "true" is the sampled same-fraction deviation):

| turn (oval move) | k = 1 | k = 2 new/today (new/true) | k = 4 | k = 8 |
|---|---|---|---|---|
| 12.6° (644) | 1.000 | 1.110 (1.104) | 1.166 (1.150) | 1.169 (1.147) |
| 13.8° (642) | 1.000 | 1.121 (1.113) | 1.170 (1.151) | 1.171 (1.146) |
| 25.0° (1394, 636) | 1.000 | 1.194 (1.166) | 1.207 (1.146) | 1.210 (1.151) |
| 29.9° (643) | 1.000 | 1.211 (1.171) | 1.231 (1.143) | 1.235 (1.151) |
| 57° (whole flat) | 1.000 | 1.383 (1.225) | 1.470 (1.171) | 1.489 (1.143) |

On a piece, the new demand is at most about 17 % over the true deviation
(23 % at k = 2 on a 57° turn). Today's is up to 10 % under at 30° and 42 % under
at 60°. In absolute terms, at 643 / k = 8 the change is +0.4 µm per chord.

**On the shipped oval and round-bar programs it changes nothing.** Every refused
oval chord in the scoping logs is a straight move, which is one piece and keeps
today's drift exactly: the code takes today's path, so the result is the same to
the bit. Flow and Guided emit arcs only where the pose holds (#6324), and such a
move also takes today's path. No move count or digest moves.

**Not done here.** Splitting a straight posed move into k proof pieces, which
would make today's exact whole-move drift smaller (Route C's "tighter proof"),
would loosen the guard. It needs its own decision and is not part of this fix.
The planner is untouched; Route A is separate work.
