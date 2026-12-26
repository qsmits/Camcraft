## #9214 - A declared block under the cut side of a stepped model: tests only

**Decided:** This change adds four tests and no source code. The rules of
#9199 (PR #9205) already refuse the two jobs of the issue. The tests are in
their own file of the `drill_prior` suite.

**Why:** On `32761c4f86`, the head of #9205, the two jobs were refused and the
two controls gave the correct result. Two rules hold the jobs: the gap under
the carried stock, and the gap between two declared layers. Each rule alone is
sufficient. The two jobs post only when the two rules are off together. No
other test of the suite has a stepped model that is cut on its high side and
then turned side-on.

**Dropped:**
- A second fix in `app::setup_stock_between`. It would repeat the rule of
  #9199 in a second place.
- The tests in PR #9205. The agent that wrote them was named for a review of
  that PR.

**Different from the issue:** The frame of Setup3 is moved (X by -15, Z by
-35), and the part is the block of the shared test fixture. The position of
the tool against the material is the same.

**The Retract plane:** The disc hops with its holder over the whole stock. The
first form of the tests hopped low, over the wall that Setup1 cut down. Since
#9001 the rapid law refuses that hop, because it does not read the cuts of an
earlier setup (a known limit, on the safe side). The hop is correct: the holder
has 4 mm of air. That refusal is #9278. These tests are for the feeds.

**Cost to change later:** Low. The file uses the helpers of the tests of
#9073, #9139 and #9140.
