# docs/decisions - one file per PR, gathered into RECOMMENDED.md at the cut

Issue branches never edit `RECOMMENDED.md`. Every branch appending to the
end of one shared file made each merge re-conflict every other open PR
(user, 2026-11-08: "this is getting annoying"). Instead, a PR records its
decisions in its own file here:

    docs/decisions/<issue>-<slug>.md      e.g. docs/decisions/208-axis-point.md

Use the same entry format as `RECOMMENDED.md`: a `## #N - <title>` heading,
then **what was decided**, **why**, what was considered and dropped, and
what it would cost to change later. One PR, one file. A review fix on the
same PR edits that PR's file, never another PR's.

At a minor or major cut, `cargo xtask decisions --version X.Y.Z` (or its
wrappers `scripts/collect-decisions.ps1` / `.sh`) appends every file here, in issue-number
order, to `RECOMMENDED.md` under a `## vX.Y.Z` heading, then deletes those
files. This file, `README.md`, stays.

## Decision index

| Issue | Decision | File |
|---|---|---|
| #5766 | A drill's hole-to-hole rapid at its R plane is re-read against the program ahead | [5766-drill-r-plane-prior.md](5766-drill-r-plane-prior.md) |
| #5659 | The set-up docs check corrects a stale safety statement that #5697 also edits, and files the two missing guides | [5659-docs-check-set-up.md](5659-docs-check-set-up.md) |
| #5684 | A cut starts at a split point; main keeps merging; the tag is on the gated release tip | [5684-split-point-cut.md](5684-split-point-cut.md) |
| #5639 | The Multi-Axis Deburr names its tilt cap and lean by field and range; list_operation_types states the range | [5639-deburr-tilt-range.md](5639-deburr-tilt-range.md) |
| #4480 | A stored Failed state: a refused generation is a record on its operation, kept through undo, redo, save and load | [4480-failed-state.md](4480-failed-state.md) |
| #5478 | The post-merge hold is a free-runner check, so runners test in parallel | [5478-post-merge-pipeline.md](5478-post-merge-pipeline.md) |
| #5488 | One derived operation state: one warning count and one state word on every surface | [5488-operation-state.md](5488-operation-state.md) |
| #5505 | The move-type key card lists the move kinds of the shown paths and yields to the heights key | [5505-move-type-key.md](5505-move-type-key.md) |
| #4498 | The menu bar is the revD set (File, Edit, View, Operations, Window, Help) from the command table | [4498-menu-bar.md](4498-menu-bar.md) |
| #5425 | The view cube in the kit look; face labels printed on their faces as a mapped glyph mesh | [5425-view-cube.md](5425-view-cube.md) |
| #5468 | Path kernel rule states the two missing points of decision D2 | [5468-path-kernel-d2-points.md](5468-path-kernel-d2-points.md) |
| #1690 | The gate builds without sccache when its server does not answer | [1690-sccache-fallback.md](1690-sccache-fallback.md) |
| #4500 | The sim replay turns the tilt chain's joint angles (r2, on main's canonical letters) | [4500-sim-joint-angles-r2.md](4500-sim-joint-angles-r2.md) |
| #3803 | The live-ai lane: ignored provider smoke tests that skip without a key or a server | [3803-live-ai-smoke.md](3803-live-ai-smoke.md) |
| #5169 | Suppress single automatic tabs of a sheet profile by a world X, Y point | [5169-suppress-tabs.md](5169-suppress-tabs.md) |
| #4095 | Klartext post: helix as CC + CP IPA IZ DR | [4095-klartext-helix.md](4095-klartext-helix.md) |
| #4095 | Klartext post: every iTNC 530 release from 340422, flags decide the words | [4095-itnc530-releases.md](4095-itnc530-releases.md) |
| #4095 | Klartext post: the TNC 640 on a manual change machine; cycle names, M137 and cycle 9 as flags | [4095-tnc640.md](4095-tnc640.md) |
| #5184 | 3D Pocket keeps to its picked faces; a pick that cannot limit it is refused | [5184-pocket3d-picked-faces.md](5184-pocket3d-picked-faces.md) |
| #1449 | 3D Pocket: pre-drilled entry on the plain ladder, by the 2D Pocket's proof | [1449-predrilled-3d-rough.md](1449-predrilled-3d-rough.md) |
| #5137 | Haas left-hand tap as G74 under M4; `PARAM TapHand` and the `leftHandTapping` flag | [5137-haas-g74.md](5137-haas-g74.md) |
| #5366 | The tap editor says Left-hand tap; the hint names the leftHandTapping refusal | [5366-tap-hand-label.md](5366-tap-hand-label.md) |
| #4627 | Separate chord tolerance from cusp height | [4627-chord-tolerance.md](4627-chord-tolerance.md) |
| #4095 | DIN/ISO post: helix as pole + G12/G13 G91 H Z, then G01 G90 | [4095-din-iso-helix.md](4095-din-iso-helix.md) |
| #4081 | Grbl 1.1 laser-mode post, laser machine template and machine-mode row | [4081-grbl-laser-post.md](4081-grbl-laser-post.md) |
| #1449 | The setup sheet names the holes of a pre-drilled entry, read from the cached paths | [1449-predrilled-setup-sheet.md](1449-predrilled-setup-sheet.md) |
| #5499 | Ribbon command search over the tab commands and Fold / Open as view state | [5499-ribbon-search-fold.md](5499-ribbon-search-fold.md) |
| #5228 | Workspace layout seam; panes draw as cards over the view ground | [5228-floating-frame.md](5228-floating-frame.md) |
| #5354 | The 3D view renders under the workspace cards through an off-axis lens | [5354-viewport-under-cards.md](5354-viewport-under-cards.md) |
| #5229 | The workspace runs on SolidCraft's panel host; egui_dock is gone; old setups convert one way | [5229-panel-layout-engine.md](5229-panel-layout-engine.md) |
| #5258 | Heidenhain posts: a verified manual tool change is machine-file data | [5258-manual-change-verified.md](5258-manual-change-verified.md) |
| #5198 | Refuse two part-in-spindle setups on one G43 H register with different stick-outs | [5198-shared-g43-h.md](5198-shared-g43-h.md) |
| #1449 | Slot pre-drilled entry: split the walk at its point nearest a proved hole | [1449-predrilled-slot.md](1449-predrilled-slot.md) |
| #5417 | DIN/ISO post: NC 340 420 writes G62 P01 only with software option 2 | [5417-itnc420-option2.md](5417-itnc420-option2.md) |
| #5439 | 2D Contour ramps in the lead-in air first and posts arc leads as helical arcs | [5439-contour-arc-lead-ramp.md](5439-contour-arc-lead-ramp.md) |
| #5441 | A DXF profile in a 3+2 setup lies on the setup's own top plane | [5441-dxf-3plus2-plane.md](5441-dxf-3plus2-plane.md) |
| #4882 | Path-kernel contributor rules on main | [4882-path-kernel-contributor-rules.md](4882-path-kernel-contributor-rules.md) |
| #1511 | Stock soft-jaw presets, slice 1: a bundled data file, `JawSpec` on the soft jaw, MCP and script | [1511-soft-jaw-presets.md](1511-soft-jaw-presets.md) |
| #5497 | The Display pill holds Display and four view buttons and never hides; the other view tools are rows of the Display menu | [5497-display-pill.md](5497-display-pill.md) |
| #5494 | WCS page turns state why they are off; view cube TOP upright and a caption (#5495) | [5494-wcs-cube-polish.md](5494-wcs-cube-polish.md) |
| #4081 | Laser Profile on a whole placed DXF profile; picked chains wait for #1870 | [4081-laser-dxf-chain.md](4081-laser-dxf-chain.md) |
| #5500 | The revD ribbon: workflow tabs, groups with their names under the buttons, one card | [5500-ribbon-tabs.md](5500-ribbon-tabs.md) |
| #5503 | The Issues card under the view: rows from the one operation state, fix buttons on existing commands, folds to the Issues pill | [5503-issues-card.md](5503-issues-card.md) |
| #5609 | A layer picked for a pocket refuses by name when the chainer rejected geometry on it; a repeat is let through | [5609-picked-layer-lost-loop.md](5609-picked-layer-lost-loop.md) |
| #5572 | A planar chord certificate also tries the chord with its ends on the region's micron lattice | [5572-chord-lattice.md](5572-chord-lattice.md) |
| #5675 | The replay timeline keeps its finite prefix and says truncated when the time sum would overflow | [5675-finite-timeline.md](5675-finite-timeline.md) |
| #5703 | The v0.30.0 guide refresh: batches, items left out, statements checked against the code | [5703-v030-guide.md](5703-v030-guide.md) |
| #5665 | The developer pages docs check corrects the stale process statements and adds the light lane | [5665-docs-check-developers.md](5665-docs-check-developers.md) |
| #5756 | The fig8 2D Contour pin takes the arc ramp of #5439, after an independent check of the moves | [5756-fig8-contour-entry-pin.md](5756-fig8-contour-entry-pin.md) |
| #5682 | The catalog case 2d/adaptive-pocket gets the open-edge program of #5185, after an independent check of the moves | [5682-adaptive-pocket-baseline.md](5682-adaptive-pocket-baseline.md) |
