## #897 - a center drill spots through the pilot checks

**What was decided.** A center drill can be cut by a Drill operation with Spot
or Spot to diameter. The verify cutter reads its pilot and its cone step
(new `Prof::Frustum` atom). A spot deeper than the pilot plus the cone step is
refused by name. Every other cycle, and a cross hole, is refused by name.
The stock simulations keep refusing a center drill ("not simulated yet").

**Why.** The old refusal closed every hole cycle for this tool. The checks can
now judge the stepped tip, so the refusal moves to the cases that stay unsafe:
a full-diameter plunge and the dexel model, which has no stepped atom.

**Safe side.** The swept keep-out reads the step as its circumscribed
cylinder, so it can only over-report. `Radius` reads the pilot radius down to
the pilot length and the cone step below it; `Radius::at` is not edited
(PR #7283 changes it, so the two merge in either order).

**What later operations may count on.** Nothing. A center drill is credited
no removed stock to a later operation (`rest/ahead.rs`, `credits_removal`):
its body is wider than its pilot, so a full-diameter or cone credit would
call stock empty that it never cut, and a later rapid or pre-drilled entry
would enter metal. Every reader of the program ahead (the R plane law, the
rapid law, the pre-drilled pocket entry, the turned family's pilot credit)
reads the stock around a center drill as standing. A spot drill is still
credited its point cone. The match on the tool kind is exhaustive, so a new
tool kind does not compile until it is decided there.

**Depth.** The cone-step limit counts from the top of the material over the
hole (raw stock above the mouth included), and the limit in the refusal is
rounded down to the micron, so that the depth it names is accepted.

**Stock simulation.** A program with a center drill is not stock-simulated:
the post shows "stock sim did not judge this program". The guide says so.

**Dropped.** A stepped dexel atom (needs its own slice). Allowing a deeper
spot with a warning (a silent wrong answer is the worst failure).

**Cost to change later.** Low: the depth rule is one function
(`spot_kinds::cone_depth`).
