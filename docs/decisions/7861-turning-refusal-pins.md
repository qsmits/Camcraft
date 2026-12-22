## #7861 - The turning refusal of the cut kernel is pinned at each limit

**What was decided.** `CutItem::check` in `crates/gpu/src/cut.rs` stays as it
is. The missing test that the review of PR #7623 named came to `main` with that
PR (commit d6cc0dc5a). This PR adds three tests for the parts of the same
refusal that no test held: an accepted hull of 1 to 10 points, a bad number in
any of the ten vertex slots, the limit of 1e6 mm on both signs, and a negative
`r`.

**Why.** On `main`, seven other changes of this refusal left each test of
`camcraft-gpu` green. The check is the only guard between a hand-built item and
the kernel. The kernel and the CPU law both cut the count to ten without a word,
so a wrong count that passes the check gives a wrong cut, not an error.

**Considered and dropped.**

- Removal of `v.is_finite()` from the vertex check: the limit on `abs` refuses
  NaN and infinity too, so no test can hold it. It stays, because it says what
  the refusal is for.
- Tests through the GPU path: each entry of the kernel calls
  `CutInput::check` first, so the tests call it directly and need no adapter.

**Cost to change later.** Low. The tests read `CutInput::check` and `cut_cpu`.
