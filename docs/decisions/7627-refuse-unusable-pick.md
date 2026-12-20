## #7627 - Refuse at the pick a feature that the operation kind cannot use

**Decided.** One shared check, `operation::feature_kind_refusal`
(`crates/app/src/operation/picks/kind_door.rs`), now runs in
`SetOperationGeometry::build`. The viewport pick and the MCP tools
`set_operation_geometry` and `pick_in_box` all go through that command,
so all of them refuse at the pick a feature that the kind cannot use. The
MCP door (`mcp::pick::kind_door`) calls the same function first, so the
tool error has no "invalid parameters:" prefix.

- Drill, Bore and Thread refuse a flat face (`FeatureSel::Face`) and a
  point (`FeatureSel::Vertex`) when the pick is not a height source.
  The refusal names the pick and says what to pick instead ("pick a
  round wall or a round edge, or use Detect holes"). Their hole list
  comes from Detect holes or a hole pick (`material_of` reads only the
  entity), so a flat face or a point is never a hole. #7644 corrects
  the rest: clearance, retract, top and bottom can be From: Selection,
  and then the face or the point is allowed while the hole list is
  not empty.

**Scope.** The issue asks for each operation kind. A table of the usable
feature types for each of the about 50 kinds is a design task of its own,
and for many kinds the code gives no clear answer today. This PR fixes
Drill and Bore (the pin that "Done means" names) and Thread, in the shared
path, so a new kind is one more arm. The other kinds are in #7644. So are
the finer checks (a curved face that is not a cylinder, an edge chain
that is not a circle) and the viewport pick filter.

**Dropped.**
- Moving the two older MCP-only rules (Multi-axis Contour, Rotary Flow
  and Rotary Guided take edge chains only; a region kind refuses a point)
  into the command. The test suite `vertex_pick` picks a vertex on a Face
  operation through the command on purpose (a vertex pick round-trips
  through undo and the project file). The rules stay in the MCP door as
  before, and #7644 decides them for the viewport.
- A check in the UI only (`state_geometry_pick.rs`): MCP would differ
  from the viewport again.
- Refusing a `Patch` that is not a cylinder for the hole kinds: this needs
  the patch triangles and `classify_patch` in `valid_pick`, which is more
  than this issue needs. It is in #7644.

**Cost to change.** Low: one function with one arm for each family of
kinds, and its unit tests next to it.
