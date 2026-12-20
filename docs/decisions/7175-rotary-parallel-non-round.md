## #7175 - Rotary Parallel on a part that is not a shape of revolution (first slice)

**Decided.** When the whole-model revolution judge (`axis_stated::judged_any`)
refuses Rotary Parallel's stated rotary line and the fit cannot read the
model as a revolution it trusts (the freeform arm of the scoped conflict
detector, `rotary_parallel_wrap::freeform_line`), the kind takes the stated line
and plans wrap passes with a new contact law
(`multiaxis::rotary_parallel_wrap`): one pass along the axis at each index
angle, each station a radial ball drop onto the real facets, pushed out to
the ball radius plus the chord margin, chorded by the shared swept-ball walk,
split at air, linked over the retract cylinder. This is the Rotary Guided
kernel with a twist of zero: the slice hands the kernel one straight guide
along the axis, off the part. The kernel's `prove_path` proves every emitted
move against every facet, unchanged; a move it cannot prove refuses the
program by name. A round part keeps `judged_any` and the laid raster, byte
for byte (pinned by a digest). The verify resolver and the radial heights
read the same fallback (`rotary_stated::judged_parallel`, `holds_any` then
`holds_any_scoped`), so verify turns about the line the path turned about.

**Why.** The claim before this one showed that the laid raster cannot pass
the strict swept-ball guard on any shape (it dips 0.2 to 0.8 um into the
oval, the cam and the rounded square, 13.8 um into the round bar). Loosening
the guard is against the safety floor. The radial-drop kernel already passes
the guard by construction (stations stand `r + margin` off the part, chords
are accepted only when their sweep keeps `r + margin / 2`), and it already
ships in Rotary Guided. Reusing it adds no new contact law to review.

**Only the freeform arm.** The scoped detector also accepts a trusted revolve
whose fitted line lies within 3 % of its radius of the stated line. Rotary
Parallel keeps refusing that case with the align-the-part words (pinned by
`rotary_stated_axis::a_common_translation_does_not_defeat_the_stated_line_judge`):
a revolve off the stated line is most likely a work offset set wrong.

**The screw rotor.** The helical rotor of #2772 on a stated A is no trusted
revolve, so Rotary Parallel now plans wrap passes there instead of refusing.
Passes along the axis cannot reach into the helical flutes everywhere: the
verify names the rest they leave (2.2 mm) and blocks the post; it finds no
gouge. The rotor still cannot be posted: the old refusal's effect, no program
for it on the machine, is kept by the verify's block, so no rule is loosened.
Rotary Contour still refuses that part. The test that pinned the old refusal
now pins this, and asserts that the blocking rest warning exists.

**Spheres off the line.** A sphere's fit answers every axis alike, so the
first freeform arm took it on the statement alone, even off the line. Now
`freeform_line` solves for the point the facets' normal lines meet; when
they meet one (within 3 % of the part's radius, the fit's own `REL_TOL`)
the stated line must pass that close to it, or the align-the-part refusal
stands. A sphere 0.2 mm or more off the line is refused (0.5 mm pinned);
0.05 mm off it, the whole-model judge already accepts it as on main.

Dropped: refusing every part the fit calls isotropic. The lobed profile in
the #7175 report sits inside that bound (normal moments 1065/1767/1767), so
that rule would refuse the very part the slice is for.

**Known limit.** A part with no revolve and no single normal point (an oval,
a cam, a lobed bar) has no centre the fit can read, so a stated line off its
centre is taken as stated. The passes are still proved clear of the part by
the swept-ball guard, and the verify still runs; but the part is cut about
the stated line, not about its own middle. So the program carries a note,
never a refusal (a part may be clamped off its centre on purpose), when the
line misses the area centroid of the part's faces by more than `REL_TOL` of
its radius about the line: "the stated rotary line runs X mm from the part's
centre ... check the work offset". The centred bars, the ellipsoid and the
lobed profile of the report get no note; an elliptical bar 3 mm off gets it
(pinned). A part whose faces are lopsided about the line it is meant to turn
on (a one-lobe cam) gets the note too: it is a hint, not a verdict.

**What the shape tests read.** No ball centre inside the part, at nine points
along every feed move's centre segment. The side-wall stock is read at the
facet centroids, not at the cusp crests between passes: it is the stock left
at those samples, not the worst cusp.

**Default stepover.** The stations stand the chord margin
(`min(ARC_FIT_TOL, tolerance)`) off the part, so the default stepover is the
scallop law at `tolerance - margin` (at least half the tolerance), not at the
full tolerance. Without it the stock left reached 0.0506 mm on the rounded
square at a 0.05 mm tolerance, and the verify blocked the post of the lobed
part (0.0631 mm rest). A stated stepover is used as stated.

**Dropped.**
- Proving the laid raster as it is: refused by the guard on every shape.
- A looser guard allowance: a safety-floor change, not this slice's to make.
- A Rotary Parallel copy of the radial-drop pass code: the Guided kernel is
  the same law; one copy is reviewed once.

**Refused by name, not read yet (later slices):** a radial band (top or
bottom radius), picked faces, lead or lag (the kernel's own refusal). Rotary
Contour and Rotary Offset keep the whole-model judge and still refuse a part
that is not a revolve. No G93 feed.

**Known effect.** A steep end face (a mitered end) stops a pass only once
the Guided steep-end stop (#7176, PR #7215) is merged; before that the kernel
refuses the program at the end face with its jump refusal. Messages and notes
of the kernel name Rotary Parallel; its guide and twist notes are dropped.

**Cost to change later.** The wrap entry is one function; a dedicated pass
family (for example both-way passes, or an angular band) is a parameter of
the Guided kernel already (`RotaryGuidedLinks`, `angular_band`).

**Stock to leave on the wrap passes (#7409 merged into this branch).**
Chosen: the wrap passes read Rotary Parallel's `stock_to_leave` the way
#7409 reads it on the round path and on Flow and Guided
(`rotary_parallel_wrap::rotary_parallel_wrap_leave`). The kernel plans, guards and
proves with the ball grown by `s`: the radial drop, the push-out, the guide
and the swept-ball proof. Shank and holder keep their real sizes. The tips
are then laid down `s` along each pose (`lay_down`). The real ball's
scallop ceiling and default stepover are read before the growth, so the
cusp stays the real ball's. At `s = 0` the old function runs unchanged.
At 0 the leave entry and the kernel called direct are compared whole in one
run (no stored digest). Why: before this change, the wrap arm planned at 0 and the
verify judged the grown part. With 0.3 mm that blocked the post as a 0.290
mm Envelope gouge (an elliptical bar and a two-lobe cam): visible, but a
false reading of a correct request. Dropped: refusing a stock to leave
above 0 on a part that is not a revolve. The grown-ball wrapper is a few
lines, and the kernel already takes any ball.

**"Do not touch" on the wrap passes (#7407, merged to main as #7493).**
Chosen: the wrap passes keep clear as Rotary Guided does, because they are
the Rotary Guided kernel (`rotary_parallel_wrap_avoiding` calls
`rotary_guided_avoiding`): a pass stops short of a protected item and goes
on after it, and a link that comes too near one is refused by name. With a
stock to leave the grown tool reads the keep-out through `grown_keepout`,
so the allowance is counted once. With no item the program is unchanged
bit for bit. Pinned by
`rotary_parallel_non_round::avoid::the_wrap_passes_keep_clear_of_a_protected_end_cap`
(at 0 and at 0.3 mm). Why: after the merge the wrap arm called the kernel
without the items. The full-tool proof then refused the program ("violates
'Do not touch' ... 0.331 mm short of 0.50 mm clearance"). That was not
silent, but it was a refusal of a request the kernel can serve. Dropped:
refusing the combination by name. The kernel already has the keep-out.
