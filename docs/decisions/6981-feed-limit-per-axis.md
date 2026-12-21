## #6981 - A feed move is judged by each axis's share of its feed

**Problem.** The machine check held every feed move to the slowest stated
feed among the axes it drives at all (`Machine::feed_ceiling`). On the
shipped "Grbl 3-axis" machine (X and Y 4000 mm/min, Z 1500) any move with
the smallest Z change was refused above 1500: every 3D finishing move, every
ramp and every helix entry. The cutting-data suggestion is held to the X/Y
ceiling (4000), so a job at the app's own suggested feed was refused by the
app's own post. A move along `(dx, dy, dz)` of length `L` at feed `F` drives
each axis at `F |dk| / L`, so a shallow move at 4000 drives Z far below
1500. No decision record or issue chose the old rule; it came with the first
machine-limit check (M2.3 C).

**Decided.**
- `machine::feed_share` (`crates/post/src/machine/feed_share.rs`):
  `axis_shares(mv)` is the fraction of the commanded feed each of X, Y, Z
  runs at - the direction cosines of a straight move; for an arc, the whole
  in-plane speed `a / L` for each in-plane axis (exact when the sweep
  passes that axis's direction, conservative otherwise) and `|dw| / L` for
  the normal axis (a helix). `Machine::move_feed_ceiling(share)` is the
  least `Fk / share_k`: the largest feed at which no axis passes its own
  maximum. A degenerate arc is judged by the slowest-axis rule over the
  axes it names.
- The post's machine check (`MachineCheck::check_path`) and the default
  machine's check (`posting_default_machine`) refuse a move whose feed is
  above that ceiling (`feed_problem_in`). A move along one axis gets the
  old sentence ("feeds 4001 mm/min, X tops out at 4000") and names the axis
  that moves (the old text named the first listed axis with that limit, so
  a pure Y move on a machine with X and Y equal read "X tops out"; same
  verdict). A move that shares its feed names the axis speed and the move's
  largest feed: "feeds 4000 mm/min, which drives Z at 2828; Z tops out at
  1500, so this move may feed at most 2121".
- The shares are read in the path's coordinates. The per-axis rule holds
  only where those coordinates ARE the machine's linear X, Y, Z slides: on
  a mill (`Kind::Mill`, declared or inferred from an X, Y, Z file), for
  milling work, with the tool upright and C still. Everywhere else every
  move keeps the slowest-axis rule and its old wording, exactly as before
  (review of `723b20cd3`):
  - a lathe (`Kind::Lathe`): a turning path lays its radius on the world
    +Y meridian, which a lathe posts to its X slide, and a thread is XY
    half turns about the spindle axis, where the spindle turns and the
    slides do not. Judged per axis, a taper on the shipped 2-axis lathes
    passed at 3 to 5 times the X limit, and a coarse thread half turn
    passed where the base refused it;
  - a mill-turn (`Kind::MillTurn`): its turning work lies on the same
    meridian; its milling work keeps the slowest-axis rule too, so no
    turning path is judged per axis whatever its X and Y limits are;
  - each other kind (plasma, waterjet, laser, wire and sinker EDM) where its
    path reaches the post's machine check;
  - a part turned in a mill's spindle (part-in-spindle, #3406) and any
    operation that is not milling work: the setup works as a lathe, its
    tools stand on the table, and its meridian is not the mill's X and Y
    (`app::machine::feeds_on_slides`, read by the machine check and by the
    default machine's check);
  - a path with any move that leans the tool or turns C
    (`machine::path_posed`): a move that ends upright still turns from the
    pose before it (a 4th-axis turn timed over the move), and a non-RTCP
    trunnion section runs upright moves on a turned platter.
  A per-axis rule for those frames needs an explicit map from the path's
  frame to the slides (the meridian to X, a spindle arc to Z and C, the
  machine kinematics for posed paths, #1969): a separate decision. A
  mill path whose every move is upright (every 3-axis job, index-turned
  setups with the tool upright) takes the per-axis rule.
- The other readers of the check were read for the same mismatch and need
  no guard: the pattern copies (milling only, on an unturned WCS), the NC
  simulation's per-line check (3-axis, a square WCS, posed and rotary
  moves refused) and the stand-alone NC check (`G68` and RTCP are refused
  by the NC reader). A yaw-turned work offset does not turn the path: the
  cached path stays in table coordinates, which are the slides.
- A feed that is not a number (NaN) is refused under both rules; the base
  passed it in the slowest-axis rule. A move whose components square to
  zero is still measured (`hypot`), never read as no move.
- The check still refuses; it lowers no feed and changes no posted word.
  For a straight move the new ceiling is never below the old one, so a
  straight move that passed still passes.
- Kept: `Machine::feed_ceiling` (the slowest feed among named axes) for the
  cutting-data suggestion (`cutting_limits::Limits::of` asks it of X and
  Y), where a feed must be inside X and Y in every direction. A move in the
  X/Y plane at that feed always passes; a 3D move passes while its Z share
  stays inside Z's own limit (the helix entry law, one turn per two radii
  of drop, drives Z at about 0.30 of the feed). The operations' plunge,
  ramp and helix feeds are the generators' and are not touched.
- Not changed: a pure Z feed move at the cutting feed is still refused
  above Z's limit, because Z then really runs at that feed. The 3D
  Pocket's descent from its restart margin (`rapid_to_descent` in
  `crates/motion/src/machining3d/descent_retry.rs`) is such a move: it
  plunges at the descent feed, which is the cutting feed when no ramp feed
  is set. At the suggested 4000 on the Grbl machine those moves still hold
  the post. Feeding them slower is a generator change that moves posted
  output: a separate issue.
- Not changed: the plasma and waterjet checks (`app::machine::plasma`,
  `app::machine::waterjet`) keep the slowest-axis rule. They do not take
  the cutting-data suggestion this issue is about; moving them is a
  separate change.
- Not changed, and not judged by either rule: on a lathe the slowest-axis
  rule reads the chord's world X, Y, Z, so a radial move along the +Y
  meridian names no stated axis (a 2-axis lathe file states X and Z) and
  only its Z share, if any, is held to a limit. That is the base's
  behaviour, kept word for word here; charging it to the X slide is the
  meridian map above, a separate decision.

**Considered and dropped.**
- Guarding only `Kind::Lathe` (the review's minimum). A mill-turn turns on
  the same meridian, and a part turned in a mill spindle is judged on a
  mill: the class is the frame, not the kind word, so the rule is an
  allow-list (a mill's milling work) and every other frame is refused the
  per-axis rule.
- A meridian map for lathes now (the radius to X, a spindle arc to Z). It
  would judge turning by its slides, but it accepts moves the base refused
  and needs its own pins: a separate decision.
- Lowering the suggestion to the slowest axis on 3D operations (the other
  way the issue names). It would cap every 3D job on this machine at 1500,
  a third of what its X and Y do, to satisfy a rule that does not describe
  per-axis limits.
- Clamping each posted F to its move's ceiling (what a GRBL control does
  itself with its per-axis max rates). It would turn a refusal into a
  silent change of the programmed feed and touch the posted words and the
  time estimate: a separate decision.

**Cost to change.** Low: one module, one frame predicate and two call
sites. Off a mill the check is the base's again, word for word, so a
lathe thread half turn that the per-axis rule had refused on X (the
spindle turns, X does not move) passes as it did on the base. The tighter side
is arcs: an arc whose chord hid an axis (a half circle along X, a planar
arc whose endpoints coincide) is now judged on both in-plane axes, so on a
machine whose X and Y limits differ such an arc can be refused where the
old rule passed it.
