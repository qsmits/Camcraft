# 7372: the pre-#7409 Rotary Flow program is recorded again

**Chosen.** `rotary_flow_pre_7409.nc` is recorded again from the current
build. No generator or post code changes.

**Why.** The #7372 change (a picked closed chain is read as a closed ring)
reached `main` with #7381, made this pin red (#7610), was reverted by #7611,
and came back inside #7397 on 2026-12-20 without the new pin. The new
program is the intended one. The saved project blends between a 5 degree
edge at X 2 and the closed ring at X 16. Before, the ring lost its closing
edge: the last pass turned 355 degrees and left a 5 degree sliver. Now it
turns 360.

**Read of the difference.** 18 passes before and after, at the same 18 X
stations, with 18 Lift retracts. Pass k of 0..17 turns 5 + k * 355 / 17
degrees now and turned 5 + k * 350 / 17 before. Pass 0 is unchanged in
sweep. Cut radius stays 5.005 to 5.103. The program has 2744 lines, not
2720. The other two pinned programs (Parallel, Guided) do not change.

**Dropped.** A second revert (it removes the fix of #7372 and the edge rings
of #7397). A read of the old project as open (a project file does not state
which build saved it, and the old program leaves stock).
