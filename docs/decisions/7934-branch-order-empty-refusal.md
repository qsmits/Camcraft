## #7934 - Branch order refuses a branch with no pieces by name

**What was decided.** `branch_order` in `crates/pathkernel/src/order/branch.rs`
refuses a branch with no pieces with `Stage::Order` and `EMPTY_BRANCH`. It no
longer skips an empty branch with `continue`.

**Why.** Under the Prime Directive, a stage refuses invalid input by name
rather than dropping it in silence. Even though `distance_field` (step b1)
chains non-empty pieces into each branch, `branch_order` takes a
`DistanceField` and must not omit a branch from `ranked` and `cut_ends` if an
empty branch is passed.

**Considered and dropped.**

- Leaving `continue` with a comment that step b1 guarantees at least one
  piece: that leaves a silent drop path in `branch_order` and contradicts the
  Prime Directive.

**Cost to change later.** Low. One `else` arm in `branch_order`, `EMPTY_BRANCH`,
and one unit test.
