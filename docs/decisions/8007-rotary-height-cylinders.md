## #8007 - A rotary height that is a radius draws as a see-through cylinder

**Decided:**

1. **One cylinder for each radius, about the axis that generation turns about.** Two end circles, eight
   lines along the length and a light fill, in the height's own colour, with a name tag. It spans the
   stock along the axis (the model when there is no stock) plus the height planes' margin and 2 mm at each
   end. *Dropped:* one ring at one station (the old display: it has no length); a flat plane (a radius is
   no Z).
2. **Rotary Flow and Rotary Guided draw their Clearance and Retract as ball-center radii**, and the tag and
   the key say "(ball center)". *Dropped:* a cylinder at the tip's radius: the number on screen would then
   not be the number in the field.
3. **A radius draws no flat plane; its value stays on the heights key** ("R 16.20 mm"). A Top or a Bottom
   that is a Z keeps its plane.
4. **The axis comes from the kind's own judge, not from the whole-model fit.** Before, a part that is not
   round but has a stated axis generated and showed nothing.
5. **The fill uses the cut region's pipeline** (translucent, no depth write, no pick). The colour goes in the
   vertex class (6 bits for each channel), so there is no new pipeline and no new vertex layout. Each facet
   is there in both windings, so the wall shows from inside. The alpha is 0.05 face on and 0.21 at the edge:
   the shape reads as round, and four nested walls keep the part readable. *Dropped:* a new pipeline; a
   constant alpha (at a low value it does not read as a cylinder, at a high value four walls hide the part).
6. **The shape is built when a cylinder changes, not on each frame** (`radial_cylinder::drawn`).

**Why:** the user asked for "a transparent cylinder like the height plane, just round". The retract
cylinder is where the links turn, so the user must see its ends and its size.

**Not changed:** toolpaths, posts, refusals and the project file.

**Cost to change:** low. The margin, the line count and the alpha are constants; nothing is stored.
