## #4350 - Doosan DNM post: M29 before G84 (rigid tap), as an option

**Chosen.** The Doosan DNM post gets the Fanuc post's boolean option
`rigidTapM29` ("Rigid tap M29 before G84", group "Cycles & arcs"), off by
default. When it is on, the post writes `M29 S<rpm>` on the block right
before each G84 block that opens a cycle group, with the tap section's own
spindle speed. A bare X Y hole in the same group gets no new M29. A new
group after G80 gets a new M29, because G80 ends rigid mode. A tap section
with no spindle speed is refused by name, not posted as `M29 S0`. The
option, its words and its refusal text are those of `fanuc.cps` (#2603).

**Why.** The issue states the design: an option, off by default, that works
as in `fanuc.cps`. On a Fanuc 0i-F / 31i control, G84 alone taps rigid only
when the control's rigid-tap parameter is set; otherwise rigid tapping is
selected by M29 S before G84 (the #2603 record names parameter 5200 bit 0 and
B-64604EN-2). The post cannot know that parameter. Off by default keeps every
Doosan program that posts today byte-identical, so no existing project's
G-code changes without the user's choice.

**Dropped.**
- M29 always on for the Doosan post (the comment of 2026-11-28 on the issue:
  every DNM the commenter has seen taps with M29). It changes posted G-code
  for every existing Doosan project, and the issue asks for an option. A
  later change of the default is one word in the option's declaration and
  a regenerated golden; it is left to the maintainer.
- M29 on every hole: rigid mode holds until G80, so a repeat is not needed
  (as #2603).
- The four control questions of #3498 (M29 with the spindle on, the spindle
  state after G80, a speed change inside a tap section): they hold for this
  post as for `fanuc.cps` and wait for a run on a control. The pitch check of
  point 4 is already in this post (`tapPitchHolds`, #3699).

**Cost to change later.** One option line and two blocks in
`assets/posts/doosan-dnm.cps`, pinned by
`crates/post/tests/script_cycles/doosan_rigid_tap.rs` and its goldens in
`crates/post/tests/golden/rigid_tap/`.
