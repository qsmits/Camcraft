## #5319 - Sheet profiles: place and suppress tabs with a click in the viewport

**What was decided.** A "Pick tabs" button on the Passes tab of the Plasma,
Laser and Waterjet Profiles arms a viewport pick, and the viewport draws the
profile's tabs where the generator lays them (`sheet::tabs_marks`, read over
the same input as Generate). A click takes one of two actions only. A click
within reach of an automatic tab's gap middle suppresses that tab: its exact
gap middle goes into `tabs.suppress`. Any other click places a manual tab at
the point. The new tabs are laid again with the generator's own rule, and a
pick that the rule cannot hold is refused by name and changes nothing. Each
landed pick is one `EditOperationParams` on the stored operation.

- **The click is cast onto the sheet top plane**, not resolved as a feature
  pick. A DXF profile has no faces, so a feature pick would find nothing on
  it. The plane works the same for mesh sources and DXF sources.
- **Reach.** The viewport reach is max(half a tab gap, 8 px at the plane).
  MCP has no pixels, so `pick_sheet_tab` uses the half gap exactly. The half
  gap is the tab width / 2 + the kerf / 2, the half that `tabs::lay` uses.
- **`list_sheet_tabs` is an addition** beyond "a point in, the edit out". An
  agent has no viewport, so it cannot see where the automatic tabs were
  laid, and it needs those positions to aim a suppression. The pick's answer
  also carries the tabs after the edit.
- **The edit is queued as a command.** A click pushes the same
  `CommandKind::PickedHole` edit that a hole pick pushes, and the MCP tool
  stores through `hole_pick_tools::store_params` (#7303). Neither front end
  has its own `history.execute` site: the boundary ratchet
  (`history_execute_sites`) refused the two sites of the first version. No
  new `CommandKind` variant is added, because `state.rs` cannot grow.
- **The armed flags are grouped.** The hole pick's armed flag and the new
  tab pick's flag share one `OpPicks` value on `OpUi`, so the re-mirror after
  a landed pick keeps both armed.
- **Marks follow the draft.** The marks are drawn from the page draft, so
  typed values show at once. Like Pick holes, a pick is refused while the
  page holds edits that are not applied.

**Why.** These are the issue's "Done means" items: the tabs are shown, a pick
places and suppresses, the MCP tool matches the pick, and the pin tests cover
the pick and the hit test. Reading the generator's own layout means a mark
stands where the cut leaves its gap. Parity pins for plasma, waterjet and
laser compare the marks with each generated cut.

**Dropped.**
1. **A toggle** (a click on a manual tab removes it, a click on a stated
   suppression restores it). It goes beyond the issue, and the plan review
   asked to leave it out. A click near a manual tab is a "place", and the
   overlap refusal answers it. Proposed as a follow-up issue.
2. **Marks only in the pick's answer.** An agent would then have no way to
   read the tabs before its first edit.
3. **A shared kerf-ring helper for the emitters and the marks.** It would
   touch the emitters. The parity pins guard against drift instead.
4. **A new `CommandKind::PickedTab` variant.** `state.rs` cannot grow.

**Cost to change later.**
- A toggle is a third and a fourth action in `operation::pick_sheet_tab`.
- Drawing suppressed tabs needs a lay without the suppressions.
- A shared ring helper would let the emitters and the marks call one
  function.
