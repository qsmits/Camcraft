## #7436 - A Drill on a stock source reads the stock through the prior grid

**What was decided.** When a Drill's source is the stock (`SrcRef::Stock`), the Drill arm of `generate` passes no finished part, and passes the judged stock (the carried box where #319 set one, the source stock otherwise) as the stock argument to `drill_reach::axial_reach` and to Auto's `drill_prior::material_tops`. `r_plane_clear` and the reach laws already read the stock argument through #89's prior grid, so an earlier Face or pocket of the setup now counts, as it does when a part model and a stock are both set. `bore_ahead::judge` in the same arm already read a stock source this way.

**Why.** With no part model, the stock is all the material there is. Passing it as the part made it the one surface no earlier operation could lower, so a Face never counted (the issue). The swap reuses the laws as they are. The R-plane law, the reach laws and the prior grid are unchanged, and so is every Drill whose source is a model or a selection (a stock-source Drill in a setup that also holds a model is changed: it now reads the stock as stock too).

**Considered and dropped.**
- Applying the prior grid to the part argument in `r_plane_clear`. A real finished part must never be lowered by an earlier cut, so that would weaken the law for every setup with a model.
- A separate stock-only branch in `drill_top`. That would be a second copy of the same law.
- A pin for a pocket floor on a stock source. A `Pocket3D` on the stock answers "nothing to machine", and a 2D pocket needs a drawn region, which tests the sketch branch, not this one. The floor case reads the same prior grid through the same call, and the Face pin and the flute pin (a 12 mm flute reaching a hole 10 mm under a faced top) cover that read.

**Cost to change later.** One `if` in the Drill arm and its five pins. A future single stock-state model (#6555) would replace both arguments with that state.
