## #5998 - 3D Pocket with picked faces: a negative Boundary offset shrinks the picked footprint

**Decided (case 1, a negative offset).** When a 3D Pocket's source is a
selection of faces and a negative Boundary offset is the one Boundary region
control (the same rule as the positive offset of #5678:
`AreaControls::shrinks_selection`), the offset now shrinks the footprint of
the picked faces, with the offset's corner style
(`finish_picks::limit`). The model's silhouette is still shrunk as before
(`boundary::resolve`), and `keep_region` intersects the two. So the tool
centre stays the offset plus a tool radius inside the picked floor: at the
outer walls, in their corners, and round an island. Before, the offset
shrank only the silhouette, and a picked floor away from the silhouette's
edge was cleared to its full footprint. The help text says that the offset
shrinks "the selection's area". This change tightens the cut area only; it
never makes the tool cut more.

**Refusal.** A negative offset that leaves nothing of the picked faces is
refused by name ("3D Pocket: the negative Boundary offset leaves nothing
of the picked faces - make the offset smaller, or re-pick"), never read as
the whole model or the silhouette. With several picks, a pick that the
inset removes completely while others remain is dropped without a note:
that is what the offset means (it shrinks the picks' area), and it only
ever cuts less.

**Decided (case 2, an offset with other Boundary controls).** A positive or
a negative offset together with a containment, an extension, an extra
boundary or an open boundary still does not move the footprint of the
picks: it moves only the Boundary area that the picks are cut to (the
model's silhouette, or with an open boundary that boundary's chosen side,
which replaces the selection's area before the offset), not the picks'
footprint. The operation now says so by name in a note on the toolpath.
The note is new output on a project with a positive offset beside other
controls, but its toolpath does not change, so it needs no stamp salt. The
order of the area law (offset, then extension, extra boundaries and
containment) is defined on one region; to apply it to the footprint of the
picks as well needs a design of its own for each control (for example, an
extension past an exterior edge of a picked floor). That was considered and
dropped for this PR: the note makes the result visible, which the Prime
Directive asks for, and it changes no toolpath.

**Not changed.** A zero and a positive offset take the same path as before
(`shrinks_selection` is `None` for them). The 3D Finish's picks are not
changed (its offset was not part of #5998).

**Saved projects (stamp salt).** Case 1 changes what the 3D Pocket cuts,
so a path cached under the old law is known to be wrong (the over-wide
clear of #5998). By the rule in `stamp.rs` (#3704) such a cache must read
Stale. As #5678 did for the positive offset, this PR adds a narrow salt in
`boundary_ctx.rs` (`camcraft-pocket3d-picked-offset-5998`): a 3D Pocket on
a selection whose `shrinks_selection()` is set. Only that case's stamp
changes; no offset, a positive offset, a negative offset beside another
control, an entity source and a 2D Pocket keep their stamps
(`stamp_5998_tests.rs`: `a_picked_3d_pocket_under_a_negative_offset_alone_takes_the_5998_salt`).
A saved project with such an offset reads Stale once, and cuts the smaller
area when generated again. A bump of `GENERATOR_OUTPUT_VERSION` to 8 was
the other option. It was dropped: it makes every saved cache read Stale
once, and it touches `stamp.rs`, which several open PRs also edit.

**Cost to change later.** Case 2 can move into the footprint one control at
a time: replace the note for that control with a footprint law and its
pinning test.
