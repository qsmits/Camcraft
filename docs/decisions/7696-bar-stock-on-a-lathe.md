## #7696 - The proposed stock of a lathe setup

**Decided (provisional, 23 Dec, for the UI owner).** While a stock is only
proposed, a setup on a lathe gets a round bar about the parts along Z: the
largest radius plus the allowance, the allowance at both ends, and 25 mm more
to clamp at the chuck side (`stock_proposal::CLAMP`). Another machine makes it
a block again. A stated stock never changes, and the type of
the stock stays one click.

**Dropped.** A bar on a mill-turn machine: its first setup can hold a block.

**Cost to change later.** Small: one test in `stock_proposal`.
