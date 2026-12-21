## #5565 - Lathe Threading: tapered threads

**What was decided.**

- The taper is one new optional number of the Threading operation's infeed
  plan, `ThreadInfeed::taper`: the change of DIAMETER per unit of axial
  length along the cut (toward the chuck, the way every pass travels).
  Positive grows toward the chuck, the external pipe thread cut from its
  small end at the free end. `0` is the straight thread. NPT (ASME B1.20.1)
  and BSPT (ISO 7-1) are both 1 in 16 on diameter: `PIPE_TAPER = 0.0625`.
- The issue offered "the diameter at the end of the thread (or the taper per
  length)". The claim's plan said "end diameter". We took the taper per
  length: this kernel reads the start diameter from the model (the window's
  crest), not from a parameter, so an absolute end diameter would have to
  restate the model and could disagree with it. A taper per length does not
  depend on the model, and it is how the standards state a pipe taper.
- The field sits in the infeed plan, beside `starts` (#4740), and not on
  `OpParams::Threading` or `ThreadParams`. So no existing operation literal,
  project DTO arm or MCP tool changes shape. It reaches the project file
  (`taper`, written only when not 0), the digest (bytes only when not 0),
  MCP `get_thread_infeed` / `set_thread_infeed` and the edit-time
  `infeed_plan_gate` through the plan's existing paths.
- The taper line is anchored at the model: of all lines with the taper's
  slope it is the lowest that stands on or above the model's silhouette in
  the window. On a tapered model it runs through every crest, and each pass
  keeps its ladder depth below the local crest. On a straight model it
  touches the crest at one end and stands above it elsewhere. So a taper
  never cuts deeper than the straight depth below the model; the verdict
  still judges what is laid.
- Invalid input is REFUSED by name, never clamped: a taper that is not
  finite; `|taper| >= 1` (a diameter change as large as the axial travel,
  past the G32 rule that keeps F the Z lead); a taper with chip-break dips
  (the dips are laid on a straight pass); a taper that puts a pass at or
  past the axis or at or above the clearance radius; a tapered thread whose
  passes did not get their cycle record. The edit door and Generate ask the
  same `ThreadInfeed::refusal`.
- The `THREAD` record carries the taper (`ThreadCycle::taper`; stream word
  `TAPER t`, script property `Taper`, both only when not 0). On a tapered
  record `major_diameter` / `minor_diameter` are the thread's at its end, so
  a cycle's X (root diameter at the end) stays true. The G76 free-air check
  (#2878), in the kernel and in `g76_start`, uses the lowest root of the
  taper line over the infeed band (`thread_taper::band_root`).
- The verdicts read the tapered path: the wave scan takes a tapered
  half-turn's own end radius, and the chip-break dip laws read the radius
  about the taper line (no tapered half-turn reads as a dip).
- Posting: a tapered thread raises `PARAM TaperThread`. A script that does
  not declare `taperThreading = true` refuses it by name (the
  `continuousThreading` precedent), so no control cuts a straight thread in
  its place. The THREAD record's `TAPER` is the canonical word: the engine
  refuses it the same way when the optional PARAM is absent, once per
  operation, and never calls the script's cycle hook for it. A non-zero
  taper under 0.000001 is refused at the plan (the stream writes the taper
  to 6 decimals, so it would read back as a straight thread). Only `fanuc-lathe.cps` declares it: G32 passes write every
  half-turn as `G32 X(end dia) Z F(lead)`, checked against the record's
  taper; the G76 option writes the second block's `R` as the radius at the
  start minus the radius at the end (negative for an external thread that
  grows toward the chuck), and refuses a taper that rounds to `R0`. Its
  minor-diameter check allows 1.5 µm: on a taper the end root rarely
  falls on a whole micron, and the record rounds `EY` and `MINOR` to the
  micron each on its own, so they can differ by 1 µm.
- Absent taper: every path, record, stream, project file, digest and post
  output is byte-identical to before. Each new branch is gated on
  `taper != 0` (`Line::at` returns the tip itself).

**Why.** The Prime Directive: a taper the control cannot write must not come
out as a parallel thread, and a bad taper must not be quietly bent into a
legal one. The additive "absent is the old value" law of the project file
and the stream keeps old files and posts unchanged.

**Considered and dropped.** An absolute end diameter (see above). A new
field on `ThreadParams` / `OpParams::Threading` (about 40 struct literals
in tests and crates change, and it overlaps open drafts #6135 and #6118).
Clamping a steep taper to the 45-degree limit (that is a different part).
Treating a tapered half-turn as a chip-break dip in the posts (the dip laws
refuse a dip that starts a chain, and would refuse every tapered pass).

**Not done here.** The issue's "LinuxCNC lathe post": no LinuxCNC lathe
post exists (`linuxcnc.cps` is a mill post with no thread cycle; #5555 is
the issue for one). Until it declares `taperThreading`, a tapered thread
through it is refused by name. Haas, Tormach and Centroid lathe posts also
refuse by name until each writes its own taper words. No UI row yet: the
field is set through MCP `set_thread_infeed` and the project file.

**Cost to change later.** The taper per length is one `f64` in the plan,
the record and the stream. An end-diameter input can be added later as a
UI helper that writes this number. The anchoring rule is in one function
(`thread_taper::Line::new`).

The Fanuc G76 `R` sign convention (start radius minus end radius) is read
from public Fanuc-compatible lathe programming references. A maintainer
check against a control manual is welcome.
