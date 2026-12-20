## #7844 - Fix forward the red post-merge gate: test records, not a revert

**Decided.** The red post-merge gate of 4641a4dbd (train #7828) is fixed
forward. The new suite `guide_multiaxis_refusal` (#7770) gets its Gate map
block back, and the two ui tests that pinned the pre-#7644 pick law are
updated to the law #7644 decided: "a test that stored that point now expects
the refusal". The M13.4 vertex test is renamed to what it now proves
(`vertex_mode_hover_lights_a_corner_and_the_click_is_refused`), and its stage
2 (the vertex chip's Set origin) is pinned over the stored vertex pick a
point-taking kind can carry, because a viewport click no longer stores a
corner on a region kind.

**Why.** The train's behaviour change is intended: the decision record
`7644-other-kind-picks` moved the region-kind point refusal into the command
(`feature_kind_refusal`), and the train updated the app-crate `vertex_pick`
suite to the new law. What the train missed is the gate-map law for its new
suite and the two ui-crate tests that still drove the old accepting law.
Reverting the merge would undo seven reviewed PRs over three stale test
records and a missing doc block.

**Dropped.** `revert -m 1 4641a4dbd`, the fallback the ORDER named: it would
drop correct, reviewed work. Changing `feature_kind_refusal` back: the rule
is the decision record's, and the app suite already pins it.

**Cost to change.** Low: three test files and this record, no production
code.