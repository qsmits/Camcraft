## #8863 - Finished pick jobs of hidden bodies free their places

**Collect at the limit.** A preparation job was taken only when its mesh asked again, and only a body that shows asks. When a new job is wanted and all 32 places are taken, `prepare_picks` now takes each job that has ended, whoever owns it. A finished result goes into the caches, so a body that shows again has its index and edges. A stopped job keeps its entry without a receiver, so that body uses direct picks and the job does not start again.

Dropped: throwing the results of hidden bodies away (they would be made again), taking every job on every call (no need below the limit), and a higher limit (the same wait with more bodies).
