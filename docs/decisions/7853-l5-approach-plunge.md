## #7853 - L5 reads the move from the approach into the descent

**Decided.** The law grid (`tests/laws/grid.rs`) gives `descent_travel` the
last approach point in front of the descent and drops that point's own
value. A plunge from the approach into the first descent point now gives
that point no plane travel, so L5 reads a plunge into material named a
Helix as broken (the SHOULD-FIX of the #7750 review at `grid.rs:199`). The
probe of the review is the pin `l5_breaks_for_a_plunge_from_the_approach_into_the_descent`;
with the fix removed it fails.

**Dropped.** Reading every approach move: the moves before the last
approach point are above the stock and are not part of the descent.

**Cost to change later.** Low: test code only.
