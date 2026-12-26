## #9226 - A middle block is compared with the stock that the simulation has

**Decided.** The check of #9140 compares the block of a middle setup with the
stock of the setup where the carry starts. When that setup stands on an unedited
copy, and the simulation carries the stock of an earlier setup past that copy,
the block is compared with that earlier stock too. The setups between that
earlier setup and the later one are all read. The post is refused by the same
line, and the line names the earlier setup.

**Why.** Setup1 had 30 mm when Setup2 was made, and has 10 mm now. The copy in
Setup2 still has 30 mm. Setup3 declares 30 mm, and that is not past the copy. The
simulation has 10 mm in Setup4, so a holder in the material that Setup3 declares
had no finding, and the post went out.

**Details.**

- The walk goes back from cut to cut, as the simulation does, and asks
  `route::carries_past` if a copy is passed. It ends at a block that the user
  stated and that differs from the block of the setup directly before it: the
  paths of the later setups are judged on that block (measured).
- The simulation goes past a stated block that is the same as an old copy
  directly before it. That block is compared as the block of a middle setup.
- With no cut before the copy, or with a cut in the setup of the copy, the paths
  are judged on the copy. Nothing is held then.
- The two lists of cuts of #9101 are read (all, and those at their own place).
- The compare with the copy stays. So an old copy that is too small still holds
  the post, on the safe side, and its line names the copy.
- The document is read. No stamp changes, so no path reads Stale.

**Dropped.**

- To compare with the earlier stock only: the hold for a copy that is too small
  would go away. That loosens a check, and this issue does not need it.
- To refuse each old copy that is too large: a larger copy with no larger block
  after it is the safe side for a path, and such a job posts today.

**Known limit.** A later setup that has its own stock is not read by this check
(#9217 has a part of that case).

**Cost to change later.** Low: one function, `simulated_from`.
