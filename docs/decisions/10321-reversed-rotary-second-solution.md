## #10321 - Refuse a second joint solution that turns a -X or -Y rotary

- **What was decided.** Check the solved joint angles returned by
  `tilt_chain::Chain::solve` (`step.joints[0..2]`) against `r.direction[k] < 0.0`
  after joint selection (`solve_pair`), instead of checking only the input pose
  letters `[a, b]` before solving, and run that soft refusal only when
  `step.broken.is_none()` so it never hides a `Step::broken` hard stop.
- **Why.** When `AOuter` picks the second solution (`[A + 180, 180 - B]`)
  because the principal solution leaves travel (or when `unwound` / a pole move
  uses a held angle), a rotary whose pose letter was `0` can turn by `180` deg.
  Checking the solved joints catches every path (`AOuter`, `Letters`, `Unstated`
  single-axis, `unwound`) in one shared place used by `post::tilt_chain`,
  `machine::tilt_chain` (`MachineCheck`), and `sim::Traverse`. Keeping
  `step.broken` ahead of `check_reversed` preserves the standalone `post` hard
  stop (an `Error` throw) when a feed move has no continuous branch inside
  travel. At the same time, a move whose solved joint leaves the reversed rotary
  at `0` keeps its verdict.
- **What was considered and dropped.**
  - Negating the output angle in the post script or in `Chain::solve`: rejected
    because the machine travel and sign-convention rules of `#10196` treat `-X`
    and `-Y` in a two-rotary tilt chain as unnegated-angle refusals until a
    separate sign-handling change is designed.
  - Checking only in `fanuc.cps` / `doosan-dnm.cps` or checking `[a, b]` both
    before and after solving: rejected because `Chain::solve` is the single
    source of truth for both posts and `MachineCheck`, and checking input `a`
    before solving would falsely refuse a pose (such as `A180 B0`) whose
    selected second solution keeps the `-X` rotary at `0`.
- **Cost to change later.** Low: `check_reversed` is a 7-line helper in
  `crates/cl/src/cl/tilt_unread.rs`.
