## #7779 - V2 2D Contour: cutter compensation (In control, Wear)

**Decided.** Under DEBUGGING V2 PATHS, 2D Contour plans In control and Wear
with a straight lead in and out, and the old planner's span and room law
prove each lap. The maintainer session answered the ASK of the issue (coor
seq 129152, the maintainer away: the recommended option, not his word):
a straight lead kind in the finish stage, only under In control and Wear;
the law checks straight, length at least the tool radius, in cleared
material; a refusal by name where no such lead fits; never a cut wall.

- **Kernel.** The finish stage has the lead kind `Line`
  (`pathkernel::finish::LeadKind::Line`, `LeadIn::line`, `LeadOut::line`):
  one line square to the lap at its start, from the cleared side, of the
  length asked, and one line square to the lap at its end, out to the
  cleared side, that rises by the lift. It is proved in cleared material
  as the arc leads are; else `FINISH_NO_LINE_LEAD`. The contour recipe
  pairs a straight lead in with a straight lead out, does not fit the
  leads, and fits the lap without its two half edges at the seam: those
  stay lines.
- **Why a line, and why square.** RS-274 / ISO 6983 start and cancel cutter
  compensation on a linear move. A line tangent to the lap leaves cleared
  material inside a concave wall at once, so only a line square to the lap
  fits. This is an addition to the tangent invariant of design 4.5 and
  `4895-finish-leads.md` (Q14): the Arc and S leads stay tangent, and only
  a compensated pass asks for `Line`.
- **Motion.** `contour_v2_comp.rs`: under In control and Wear, the door of
  the old planner (`contour_comp::door`) refuses each lead and option that
  a span does not ride, by its own text; the Perpendicular lead is the one
  lead that it plans (In computer still refuses it: #7777). Each lap is the
  lead in, the half edge to the first corner, the fitted lap, the half edge
  back to the seam and the lead out; `contour_comp::push_span` proves the
  span (straight leads of at least the tool radius, the seam square to a
  straight cut, the inside corners, the necks and the arcs of the part
  contour) or refuses it by name.
- **The old planner refuses more here.** On the faceted round pocket of the
  comparison law, the old planner refuses In control by name ("needs the
  ring seam on a straight run"); V2 plans it, as the finish stage starts
  each lap in the middle of a straight edge. The same room law proves it.

**Dropped.** A straight lead tangent to the lap (it does not fit in cleared
material inside a concave wall). An arc lead under compensation (a control
builds the offset over a linear move; the old door refuses it too). Writing
a second room law for V2 (the issue asks for the same checks).

**Laws.**
- `pathkernel` laws `finish_line_lead`: the line is straight, square to the
  lap, of the length asked, from the cleared side, the lead out rises by the
  lift; a line that leaves cleared material is `FINISH_NO_LINE_LEAD`; a
  length that is not above 0 is `BAD_FINISH_INPUT`.
- `machining2d::contour_v2::tests`: one span with straight leads of 4 mm
  under In control (the program on the wall) and Wear (the program is the
  centre moves), no centre point past the cleared ring; a lead too long, a
  lead shorter than the tool radius and an Arc lead are refused by name.
- `view_prefs::planner_compare::v2_contour_under_control_and_wear_programs_the_span_of_the_old_planner_form`:
  under Wear both planners give one span a level, on the same side, with
  straight leads of the length asked; under In control V2 gives that span
  over the wall, where the old planner refuses by name.

**Not covered.** A V2 path is not posted (`V2_EXPERIMENTAL`), so the G41/G42
words of a V2 span reach no program yet. A picked seam (#7777: picks stay
refused).

**Cost to change later.** Low: the kind is one arm of the lead, and the
span is the old planner's.
