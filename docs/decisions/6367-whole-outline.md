## #6367 - Cut the outside of a plate with holes

When a new Contour on a single part cannot use one flat bottom rim,
propose the whole model. Store an outside-only choice for this proposal
so preview and generation agree even after reopening the project. Apply
it to the section at each depth before boundary controls. Keep the
existing single-rim proposal and the defaults of saved operations.
Changing all whole-model sources to the new rule would lose intended
inner cuts. Removing the saved choice later would require a migration
and a change to the path stamp.

For the same proposal, a single flat face at the part top can also
mean its exterior. Check that height in the setup frame and keep the
normal Auto side verdict. A pocket floor, an Inside cut, a mixed-side
refusal or explicit picks of several rims must keep their own meaning.
Treating a plate's whole top as an instruction to cut every tapped hole
would select the features the machinist was trying to leave alone.

The detailed plate exhausted the depth budget because every plane was
charged for every facet, including thread turns far from that height.
Index the triangles by their vertical span. Feed all candidates to the
usual slicer in their original order, including the snap tolerance.
Charge the budget for the candidates. Fall back to the full input on
a failed cut or unsuitable geometry. Keep the complete part for shadow,
tool clearance and gouge checks.

For an ordinary whole-part contour without a selected entry, exit or
tabs, the old all-ring plan can exhaust its allowance before the first
move. Retry the outside alone there and say so. A failed geometry check
is still a refusal. Raising the budget leaves the repeated work in place.
Projecting one top outline to the bottom could miss a wider step or
another body. A future exact-edge implementation must keep the same
checks against the solid.

For a full-depth pass that meets a built-in vise, show the highest jaw
and suggest a fixed Bottom half a millimetre above it. Use the same
program Z conversion as the height editor. Omit the suggestion when
that conversion cannot claim a work offset. Changing the cut depth
automatically could leave an unintended web. The operator chooses the
new depth, and the fixture check still decides whether it can post.
