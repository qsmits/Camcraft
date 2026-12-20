## #7644 - Refuse at the pick the feature types the other kinds cannot use

**Decided.** The shared check `operation::feature_kind_refusal` now refuses a feature type when that kind's generator, or the older MCP door, already refuses that type by name. `SetOperationGeometry` runs the check, so the viewport and `set_operation_geometry` say the same words. The MCP door calls only that function.

- Drill, Bore and Thread refuse a flat face and a point when those picks cannot be a hole and no height reads them. They also refuse a DXF sketch pick. A round wall (`Patch`) and a round edge (`Chain`) stay accepted. Whether that wall is a cylinder, and whether that edge is a circle, stays a later check: it needs `classify_patch` and `circle_of_run` on the real feature, which is more than the feature type.
- Correction of the #7627 sentence (audit of #7650, comment 7848662004). Clearance, retract, top and bottom can be From: Selection. A flat face or a point is then a height source, not a hole. The door allows it when a height reads the selection and the hole list is not empty. Drill also counts its cross-hole list. With no hole to machine, or with every height fixed, the face and the point stay refused.
- Multi-axis Contour, Rotary Flow, Rotary Guided, and a Trace with edge follow take only edge chains. This is the MCP door's chain rule, plus the generator's chain rule for edge-follow Trace. The rules move into the command.
- Deburr and Multi-axis Deburr keep a face, a patch, a vertex and an edge chain. A face, patch or vertex names the model the ride reads. Only `exclude_edges` must be chains. The generator does not refuse those source picks by name, so the door does not either. The `vertex_pick` suite stores a vertex on a Drill whose top is From: Selection, which is a kind that takes a point.
- A region kind (one whose selection authors the area, `selection_drives_region`) refuses a point. The rule used to live only in the MCP door, because a vertex on a Face operation round-trips through the command. The rule changes: a point bounds no region, so the command refuses it too. A test that stored that point now expects the refusal.
- Slot and Trochoidal Slot take a face, an edge chain, or a DXF sketch chain or layer. They refuse a point and a curved wall, in the words `slot_pick` already uses.
- Rotary Parallel, Sinker Burn and Sinker Side Burn take a face or a welded wall (`Patch`). They refuse every other type.
- 3D Pocket and 3D Finish take a face or a welded wall. They refuse a chain or a point while every height is fixed, so a chain cannot look like part of the cut. When a height is From: Selection, an edge or a point is a height source and the door keeps it. 3D Finish notes that pick and still cuts. 3D Pocket also needs a face in the same list, because the generator refuses a selection with no face. A DXF sketch is not a height source.
- Rotary Contour and Rotary Offset refuse every picked feature. Their generator already says they cannot keep to picked faces yet.
- Probe takes a face, a wall, an edge or a corner. It refuses a DXF sketch pick, in the words `probe_seed` already uses.
- A mesh-driven kind that does not read the selection (the lathe kinds, Swarf, Flow, and the rest of that list) still accepts every feature type. The generator cuts the model. This door does not invent a refusal the generator does not already say.

**Dropped.**
- The viewport click filter (`PickKinds` in `ui/src/feature_click.rs`). The armed tool is the user's Face, Edge or Vertex mode, shared with boundaries and WCS picks. The command refuses a type the kind cannot use, so the viewport cannot commit it. Filtering the click would hide a mode the user armed.
- A cylinder test on Drill, Bore and Thread, and a circle test on their edge chains. The type door does not read the shape.

**Cost to change.** Low: one function, one arm for each family, and the pinning tests next to it.
