## #7072 - a path note that reports lost coverage marks the path incomplete

**Decided.** A path note has a kind, set by the generator when it writes
the note: `NoteKind::Info` (the default, `PathBuilder::note`) or
`NoteKind::LostCoverage` (`PathBuilder::note_lost` / `note_as`). A
lost-coverage note goes into `notes` as before and also into the new
list `Toolpath::lost`. No reader reads the note text to find the kind.
A current path with a lost note reads `incomplete` (the state of #5942):
- MCP and scripts (`generate`, `get_job`, `verify`): `status:
  "incomplete"` and a `lost_coverage` key with the notes
  (`op_view::mark_incomplete`, `operation::lost_of`);
- UI: `Word::Incomplete`, so the Browser shows "incomplete", the
  operation band and the chip show "Incomplete". The op page band and
  status line give only the count ("Incomplete: 1 lost-coverage note -
  see Issues", `OperationState::incomplete_line`); the note text goes to
  the Issues card only (owner rule of #6176), in one row "<op>:
  Incomplete: <note>. See the path notes." (`incomplete_detail`);
- the project file saves the list as the additive key `lost` of the
  path cache (absent is none).

Lost-coverage notes in this PR (3D Finish, `crates/motion/src/finishing3d`):
every note that says material "stands as rest, reported not cut" (rings
refused ring entries; raster, flow, shadow, drape, morph, polar, pencil
and geodesic refused samples or runs; polar bands without a facet
plane; geodesic vertices that the boundary cannot reach), the steep
flanks "left uncut" with waterlines off, the drape boundary runs "not
draped", and the geodesic run count cap ("the rest of the field was not
marched"). Also lost coverage: the pencil and geodesic run ends that
move inward to a clear column (the stretch between the old end and the
new end is not cut; rings already counts the same trim as refused), and
the geodesic contour points that are refused (the loop opens there and
that stretch is not cut); both notes are written by
`finishing3d::link` (`note_trimmed_ends`, `note_refused_points`). The
geodesic legs that cross a bite stay information: the loop only opens
into runs, and each run is still cut. Every other note stays
information, for example the entry
substitutions of 3D Pocket (a helix, a ramp or a plunge in place of the
refused entry, which still cuts everything) and the 3D Finish ramps of a
non-centre-cutting tool.

The list rides each copy and join of a path that already carries
`skipped`: the builder, `cl` transforms (rigid, tilt frame, rotary,
copies), `machining3d::feed`, `stitch`, the boundary clip and the WCS yaw.
Each multi-axis pass that rebuilds a path from a 3D Finish base (the
5-axis stamp and its link, rapid, slide and split passes; rotary,
rotary flat and halves, radial and radial band, rotary ends, links and
pick, the entry ramp and the wrap exit) copies the notes with their
kinds (`Toolpath::copy_notes_to`, `extend_notes_to`). A source pin
(`no_multiaxis_pass_copies_notes_without_their_kinds`) refuses a plain
copy of `notes` in `multiaxis/`. It also refuses an assignment of a list
built by hand when `take_lost` does not follow it: the join of the two
halves of Rotary Parallel dropped the mark in that way. One Rotary Flow
file that writes only its own notes is permitted by name. The join of the
stepdown levels (`rotary_ladder_run.rs`) and the wrap passes of Rotary
Parallel (`rotary_parallel_wrap.rs`), both new on `main`, carry the marks
with `take_lost`. No generator below them writes a lost note today.

The reach notes of Rotary Parallel ("no pass reaches the surface over
... that surface stays uncut", `rotary/gaps.rs`) are lost coverage too.
A Bottom above the axis leaves the lower arc as the user asked, and
writes no such note. The full-turn note stays information.

A scoped stamp salt (`operation::failure::lost_salt`, called from the
stamp) makes a 3D Finish or multi-axis cache saved before this change
read Stale once, so it cannot read `ok` with its lost notes as plain
notes. Other kinds keep their stamps. A probe regenerated each salted
op of the committed examples. In the catalog cases (`rough-finish`: 3D
Finish Parallel, 3D Finish Waterline; `five-axis`: Swarf wall, Contour
surface, Flow surface; `guided`: Twist finish; `wrapped`: Wrap rough,
Wrap finish, Groove rings) the regenerate gives the same moves, notes
and warnings and no lost note, so only their stamp lines change. In
`first-continuous-4axis-part.camproj` (Journal, a Rotary Parallel) the
regenerate writes no lost note either, and its committed program is
pinned by `continuous_4axis_part`, so its stamp line changes too.
`guide-3d.camproj` and `guide-multiaxis.camproj` are not restamped: an
unsalted op there reads Stale on main too, so their caches are older
than the code. They read Stale, not `ok`; a regenerate of `guide-3d`'s
3D Finish1 writes its "ground samples refused" note as lost coverage.

The Checks card judges an `Incomplete` operation for collision and
fixture rows (main does this since #6165), so a 3D Finish path that now
reads incomplete does not drop out of the collision judgement.

**Not changed.** The post hold. `verify` still lets an incomplete
operation pass its gate, as for #5942. Whether a lost-coverage note
holds the post is the maintainer's decision (ASK on #7072). Generator
moves are byte identical; only the status changes. No
`GENERATOR_OUTPUT_VERSION` bump, which would make every kind stale: the
scoped salt above covers the kinds whose caches can carry a lost note.

**Why.** The Prime Directive says that a path that is computed only in
part is marked incomplete, not reported as done. The kind is data at
the place that knows it (the generator), so a reworded note cannot lose
its kind, and an information note cannot become a false alarm.

**Dropped.**
- Matching the note text (as `approach_page::entry_status_lines` does for
  entry notes): a text change would silently drop the mark.
- A typed note (`Vec<Note>` in place of `Vec<String>`): about 400 call
  sites and many tests compare note strings; the side list gives the same
  data with a small diff.
- Setting `needs_review`: that list is set by migrations and cleared by
  the user; a generator fact belongs to the path, like `skipped`.

**Known limits.**
- Wire, plasma and waterjet paths take no 3D Finish base and write no
  lost note today.
- The 3D Pocket notes that skip a level (`tool_fit.rs`, "Material stays
  at these levels"), leave thin rest (`thin_rest.rs`, "Stock can stay at
  these levels") or skip a rest pass (`entry.rs`, "Do not touch"), and
  the shaped waterline loop-count note, can also leave material. They
  stay information in this PR; #7280 classifies them with their own
  pins.
- The multi-axis notes of passes without a 3D Finish base stay
  information in this PR: Rotary Guided ("solid station(s) stood alone
  between air and were left uncut", `rotary_guided.rs`) and Multi-Axis
  Deburr (the edge segments that were skipped, `deburr_axis.rs`). They
  belong to the same classification as #7280.
- Rotary Parallel reads its reach, and refuses samples, before it clips
  the path to picked faces or to a radial band. A lost note can thus name
  a place outside the picks: the path then reads incomplete, never `ok`
  for a place that is not cut.

**Cost to change later.** Low: a note moves between kinds by its call
(`note` or `note_lost`); the readers do not change.
