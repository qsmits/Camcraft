## #4734 - 3D Finish keeps to its picked faces

**What was decided.** A 3D Finish whose source is a face selection clips
its path to the picked faces. The tool centre stays inside the footprint of
the picked faces along the tool axis, grown by the tool radius. The path is
still generated on the whole model, as before. The clip is the one that the
area controls already use (`finish_clip::clip_path`). With area controls
set, the tool centre must be inside the two areas.

A selection that cannot limit the path gives a note and the whole-model
path. The note starts with `3D Finish machines the whole model:` and names
the reason. The cases are: no face in the selection (edges, vertices,
sketch items), only faces that stand along the tool axis (their footprint
has no area), and picks on more than one model.

**Why.** The issue asks for the two results in these words: "The picked
faces limit the path. If a pick cannot limit it, the op says so by name."
The clip adds no new cut: each kept point is a point that the whole-model
kernel made, so the gouge laws hold. The grow by the tool radius is the
finish's own reach (the ball rides a wall with its centre a radius out),
and it is the limit that the issue's "Done when" states.

**Considered and dropped.**

- Refuse a selection that cannot limit the path. Dropped: the issue asks
  for a note, and projects with an edge selection on a 3D Finish generate
  today. A refusal would stop them.
- Limit the path by the contact point on the picked faces. Dropped: it
  needs the contact facet of each path point from the kernel, which is new
  algorithm work in `motion`. The centre clip gives the stated limit.
- A band of one tool radius around a wall that stands along the tool axis.
  Dropped for this fix: a region has no zero-area member to grow. The note
  tells the user to pick the faces next to the wall or to set a boundary.
- Facet index offsets for picks on two or more models. Dropped: the
  rotary picks (#2848) set the one-model rule, and this fix keeps to it.
- A load note for the full-depth slot cut (third point of the issue). Not
  in "Done when"; not done here.

**Cost to change later.** `operation/finish_picks.rs` holds the resolution
and the footprint. A contact-point limit replaces `limit` and the clip call
in the 3D Finish arm of `generate.rs`. No project-file field changes.
