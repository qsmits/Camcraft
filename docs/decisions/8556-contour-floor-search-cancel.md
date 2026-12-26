# docs/decisions - #8556

## #8556 - 2D Contour: the floor search of the depth walk cannot be cancelled

**What was decided.** The depth ladder of the 2D Contour
(`crates/motion/src/machining2d/contour_depth.rs`) now reaches an inner cancel
point (`crate::cancel::check_inner`) in front of each level it tries for a
ring, and in front of each floor candidate of the floor search after a
material stop. The floor search moved out of a closure into its own function,
`floor_search`, whose outer error is the cancel and whose inner error is the
named plane the part cannot be sectioned at. `ladder` and `ladder_picked` now
return `Result<Ladder, GenError>`; their only error is `GenError::Cancelled`.
The five callers (`contour_region`, `contour_avoid`, `contour_whole`,
`contour_avoid_whole`, `contour_whole_reach`) pass it on with `?`.

**Why.** Since #8530 the plane work budget counts only the facets that reach
the plane, so it no longer ends a long floor search early. The review of
#8530 measured 5.25 s for one ring in a blind slot of 120,036 facets, with no
cancel point inside. A cancel must end the contour as `GenError::Cancelled`:
not as a ring that ends early, and not as the note "the part cannot be
sectioned there", which is what folding the cancel into the existing
`unread` text would have given.

**Pins.** `contour_depth_cancel_tests.rs`: the floor search reaches more
cancel points than it has floor candidates (a blind pocket with 120 wall
bands); the level walk reaches one per level; a set flag returns
`GenError::Cancelled` from `ladder` and from `ladder_picked` at the first
cancel point; a clear flag gives the same levels and the same notes as a run
without a scope; and a cancel that lands during the plane read of the first
floor candidate ends the search at the check in front of the next one, as
`GenError::Cancelled` with no "cannot be sectioned" note. That last pin uses
a test-only hook in `contour_depth_planes.rs` (`CANCEL_ON_READ`, beside the
existing `SHADOW_FAULT`), which sets the thread's real cancel flag during a
fresh plane read in a Z range. The first three pins are red on main by their
assertions.

Four more pins came from the pre-review. A cancel inside the ladder ends
`contour_on_part`, `contour_on_picked` and `contour_whole_bodies` (Outside,
which runs the whole-model ladder) as `GenError::Cancelled`, and the first
cancel point after the read that set the flag ends the run. A caller that
swallowed the cancel would still end as `Cancelled` at a later cancel point,
so the hook also records the count of cancel points when it sets the flag
(`CANCEL_SET_AT`). A cancel during the last plane read of a ladder (the
floor candidate, which no loop check follows) gives `Cancelled`: `ladder_in`
checks once more before it returns. The floor search's Top Z arm names an
unreadable Top Z in `unread` instead of reporting the ring as not walked.
Its stop at the first illegal candidate is pinned by the work it does: a
ring that fits only the upper step of a stepped pocket reaches fewer than 10
cancel points, not one per wall band under the ledge. Each of these went
red under its mutation (a caller's `?` turned into a uniform ladder at
`contour_region` for both ladders and at `contour_whole`; the Top Z `Err` arm
turned into `Ok(None)`; the last check removed or swallowed; `break` turned
into `continue`).

**What was considered and dropped.**

- A `cancelled` field on `Ladder`, so that the signature stays: dropped. Each
  caller would have to remember to read it, and a forgotten read would post
  the partial ladder of a cancelled run. A `Result` makes the compiler check
  every caller.
- A cancel point inside `legal_at` (one per plane, flanks included): dropped.
  The flank planes of one `legal_at` call are bounded by `MAX_FLANK_PROBES`
  (256), so one check per call bounds the delay, and `legal_at` keeps its
  `Result<bool, String>`.
- A progress step (`cancel::check`) per candidate: dropped. The 2D generators
  pin their exact progress counts per level (#6956); `check_inner` counts
  apart from them.

**Output.** No change for a run that is not cancelled: `check_inner` returns
an error only when the thread's flag is set, and the search reads the same
planes in the same order. No stamp salt.

**What it would cost to change later.** Little: the checks are additive, and
the `Result` costs one `?` per caller.
