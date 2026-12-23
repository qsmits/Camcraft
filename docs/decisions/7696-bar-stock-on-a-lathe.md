## #7696 - The proposed stock of a lathe or a wire EDM setup

**Decided (provisional, 23 Dec, for the UI owner).** While a stock is only
proposed, a setup on a lathe gets a round bar about the parts along Z: the
largest radius plus the allowance, and the allowance at both ends. Another
machine makes it a block again. A stated stock never changes, and the type of
the stock stays one click.

A setup on a wire EDM machine gets a plate as thick as the part: the allowance
at the four sides, nothing under it and nothing on it. The allowance under it
stood below the lower guide, and the post refused each default job.

**Dropped.** A bar on a mill-turn machine: its first setup can hold a block.

**Cost to change later.** Small: one test in `stock_proposal`.
