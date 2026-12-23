## #6884 - the finite and range checks move from the pages into the commands (WP09 of #6875)

**What was decided.** I checked each site of the audit against the
constructor of the command it feeds. The audit's unknown - "whether each
matching command already refuses NaN" - is answered per site:

| UI site | the check | the command | the constructor before this PR |
|---|---|---|---|
| `state_wcs.rs:70` | roll/pitch/yaw finite | `SetWcsOrigin` | **no**: the page turned the degrees into a quaternion first, and `quat_from_euler` drops a non-finite axis to the identity |
| `state_wcs.rs:86` | the same | `SetWcsAtCircleCentre` | **no**, the same way |
| `state_move_by.rs:21-30` | drag distance finite | `MoveModel` | yes (`check_location`: "placement must be finite") |
| `state_move_by.rs:41-44` | ring angle finite | `MoveModel` | **no**: `quat_from_axis_angle` drops a NaN angle to the identity |
| `move_drag::document_target` | target position finite | `MoveModel` | yes |
| `turn_drag::document_target` | angle and target finite | `MoveModel` | **no**, the same way |
| `state_fixture_library.rs:196` | datum angles finite | `InsertFixture` | **no**, the same way |
| `state_fixture_turn.rs:22` | place-draft angles finite | `MoveFixture` | **no**, the same way |
| `viewport_bar_controls.rs:113-176` | typed field finite | `MoveModel` | yes for the value, and no page copy is needed |
| `state_sheet_job.rs:17` | not a finite or range check | `SetSheetJob` | the active-setup gate; `sheet_job::invalid` already owns the range |

1. **The angle law becomes one app predicate**,
   `commands::from_euler_degrees` and `commands::about_axis`
   (`crates/app/src/commands/angles.rs`). The two quaternion builders in
   `camcraft-geometry` return the identity for a non-finite axis, so a NaN
   angle cannot be caught by a constructor that is handed the finished
   quaternion: by the time `SetWcsOrigin` or `MoveModel` sees the pose, the
   NaN is already an unrotated frame. The law therefore goes where the
   angle is turned into a quaternion, and that conversion moves into `app`.
   Every caller asks the same predicate: the two WCS arms, the Model page's
   move, the Fixtures page's place draft and library insert, the ring drag,
   and the MCP `set_wcs_from_features` tool (which kept its own copy).
2. **The duplicate page checks are deleted** where the constructor already
   refuses: the drag distance in `move_model_by`, the target-position test
   in `move_drag::document_target`, the typed field's finiteness in
   `checked_input`. A NaN or an infinity typed or dragged now reaches the
   command and comes back as its own named refusal, on the same status line.
3. **The constructors are pinned** where the refusal already existed and
   had no test: `SetWcsOrigin`, `MoveModel`, `MoveFixture`, `TurnFixture`,
   `InsertFixture`, `SetSheetJob` each refuse NaN, an infinity and (for the
   sheet job) the value outside its stated range.
4. **The zero guard stays in the bar** (`checked_input`), and so does the
   text parse. The parse is about the field's text, which no constructor
   can see. The zero guard saves an empty undo step - it is not a safety
   law, and `MoveModel` must keep accepting a move that lands a part where
   it stands (a locate does exactly that).
5. **`state_sheet_job.rs:17` is not a finite or range check.** It is the
   S6 early-feedback copy of the app's active-setup gate, which the audit's
   own S6 list keeps. `sheet_job::invalid` already refuses a non-finite and
   an out-of-range job, and it is called at construction.

**The class, not just the listed instances.** Seven further sites pass a
user-supplied yaw or angle into the same builders and were not on the
audit's list. I traced each one to the number's source:

| site | where the number comes from | verdict |
|---|---|---|
| `crates/ui/src/state_vise.rs:139` | `ViseDraft::yaw_deg` (`state_vise.rs:32`), written only at `egui_app/fixture_vise_dialog.rs:182` by `num_plain_by` | refused by the field, and now by `from_euler_degrees` on the page (the fit-stock turn: by `vise::quarter_turn`) |
| `crates/ui/src/state_plate.rs:171` | `PlateDraft.yaw_deg`, written only at `egui_app/fixture_plate_dialog.rs:111` by `num_plain_by` | refused by the field, and now by `from_euler_degrees` on the page - and a placed rider's turn is refused a second time at `plate/mount.rs:79` |
| `crates/ui/src/state_accessory.rs:70` | `AccessoryDraft::yaw_deg` (`state_accessory.rs:39`), written only at `egui_app/fixture_accessory_dialog.rs:152` | refused by the field, and now by `from_euler_degrees` in `AccessoryDraft::placement` |
| `crates/ui/src/state_fixture_profile.rs:233` | the profile draft's `yaw_deg` (`state_fixture_profile.rs:35`), written only at `egui_app/fixture_profile_dialog.rs:119` | refused by the field, and now by `from_euler_degrees` on the page |
| `crates/ui/src/state_stock_pose.rs:57` (`dispatch_set_stock_yaw`) | the yaw of `CommandKind::SetStock` | **was not refused**: `quat_from_yaw` gave the identity and the status said "stock set"; now refused by `from_euler_degrees` |
| `crates/app/src/commands/fixture_turn.rs:52` | `TurnFixture::new(degrees)` | refused at `:47-49`, before the `rem_euclid` on `:52`; pinned by this PR's test |
| `crates/app/src/plate/mount.rs:97` | the `heading`: a literal `0.0` for a hole mount, `atan2` of two grid coordinates for a dowel pair | finite by construction, see below |

`num_plain_by` (`egui_app/fields.rs:225`) runs the shared number field
(`egui_app/fields_numeric.rs:68`), whose text commit is gated by
`solidcraft_ui_kit::parse_number` (`egui_app/fields_numeric.rs:115-123`);
that parser ends in `t.parse::<f64>().ok().filter(|v| v.is_finite())` in the
solidcraft-ui-kit crate at the rev pinned in `crates/ui/Cargo.toml:27`,
`crates/ui-kit/src/fields.rs:177-184` (that path is inside the dependency,
not in this repository). So a typed `NaN`, `inf` or
`infinity` never leaves the field: it is not a number there, the refusal
"Enter a finite number; previous value kept" shows, and the draft keeps
its old value. That is one seam and not four copies of the law, and a
page cannot walk around it: no other code writes those four drafts'
`yaw_deg`, and each draft starts at `0.0`.

The plate heading needs no guard of its own because its inputs are already
held finite: `Grid::check` refuses a non-finite first hole or pitch
(`crates/app/src/plate/grid.rs:142-151`) and it runs when a plate is read
from a project file (`crates/app/src/project/plate_dto.rs:33` - a bad grid
is dropped and logged, never kept) and from its parameters
(`crates/app/src/plate.rs:266`). The mount's own `yaw_deg` is refused at
`plate/mount.rs:79` and dropped on load (`project/plate_dto.rs:48`), and
`seat` refuses a non-finite pose outright (`commands/fixture_plate.rs:142`).

**The command boundary, which is where the restraint above is safe.**
`MCP` reaches `crate::commands` directly, so an agent can hand a pose to the
command a pane builds without passing any page seam. I read every command
those four paths end in. All of them refuse already:

| command | refuses already | refusal added | test |
|---|---|---|---|
| `InsertVise` (`At`) | yes: `InsertFixture::new` -> `check_location` (`commands/insert_fixture.rs:76` -> `commands/fixture.rs:51-62`) | none | `each_fixture_insert_command_refuses_a_non_finite_pose` |
| `InsertVise` (`FitStockTurned`) | yes: `vise::quarter_turn` refuses a non-finite turn before any quaternion is built (`crates/app/src/vise.rs:188-200`) | none | `a_non_finite_vise_fit_turn_is_refused_before_it_can_unturn_the_vise` |
| `InsertPlate` (`At` and `OnTable`) | yes: `InsertFixture::new` -> `check_location` (`insert_fixture.rs:76`) | none | `each_fixture_insert_command_refuses_a_non_finite_pose` |
| `InsertAccessory` (`At`) | yes: the same (`insert_fixture.rs:76`) | none | the same |
| `InsertProfileFixture` | yes: its own `check_location(location, "fixture")` (`commands/profile_fixture.rs:49`) | none | the same |
| `MoveModel` (the pose path the drags and the Model page take) | yes: `check_location` (`commands/move_model.rs:147`) | none | `move_model_refuses_a_non_finite_placement` |

So this half is a record, not a change: two tests now pin the delegations
that had none. `check_location` refuses a rotation that does not normalize
(a NaN or infinite component, or a zero norm) at `commands/fixture.rs:53-55`
and a non-finite position at `:56-60`, and each of the six commands above
reaches it - or, for the fit-stock turn, refuses the degrees before a
rotation exists.

*Measured limit, and the four page guards.* A command can only refuse the
pose it is handed. If a non-finite yaw reached one of those four drafts
without the field, `quat_from_euler` would build a finite, unrotated pose
from it and the command would accept that pose. No path in this tree writes
those drafts that way. The first version of this PR therefore added no page
guard; a later commit of the same PR did (68454385c9). At the merged head
each of the four sites asks `commands::from_euler_degrees` and refuses with
its own verb, and so does the stock yaw (1c62f8501b). They are a second line
behind the field, not dead code: without one, a new writer of the draft
places a fixture unrotated with no word. The four are pinned by
`egui_app::suites::fixture_yaw_tests` (#7916), the stock yaw by
`state_stock_pose_tests`.

**Why.** A Prime Directive law that lives only in a page is a law that the
next caller loses. The audit found six of the ten sites where the page was
the only guard, and each of them guarded a value that a geometry helper
would silently replace with the identity: a WCS that lands unrotated, or a
part set back onto its shown pose in an aligned setup, is a wrong answer
with no diagnostic. The constructor tests are what keeps the refusals from
drifting back out of `app`.

**Dropped.** (a) Giving `SetWcsOrigin` and `SetWcsAtCircleCentre` a
degree-taking constructor: it would be a second name for one law, and the
predicate is the chokepoint every caller already passes. (b) A
`MoveModel` refusal of a zero move: see point 4. (c) Changing
`quat_from_euler` or `quat_from_axis_angle` to return the identity's
absence (`Option`): the blast radius is every operation that builds a
rotation, and it is not what this issue asks for. (d) The bar's snap-step
bounds (`MIN_SNAP_MM`..`MAX_SNAP_MM`): those are ephemeral view state, not
a document write, and no command reads them.

**Wording.** The refusals changed their words (corrected in #7916; the first
version of this section named one change only). The two predicates and
`check_location` return `CommandError::Invalid`, and its display text puts
"invalid parameters: " between the page's verb and the law:

| entry | before this PR | at the merged head |
|---|---|---|
| WCS Apply, circle centre, MCP `set_wcs_from_features` | "WCS not set: rotation angles must be finite" | "WCS not set: invalid parameters: rotation angles must be finite" |
| Model page's move | "part not moved: rotation angles must be finite" | "part not moved: invalid parameters: rotation angles must be finite" |
| Fixtures page's place draft | "fixture not moved: the angles must be numbers of degrees" | "fixture not moved: invalid parameters: rotation angles must be finite" |
| library insert | "fixture not inserted: rotation angles must be finite" | "invalid parameters: rotation angles must be finite" as the Issues row; the status line says "fixture not inserted - see Issues" (#6300) |
| move by a drag | "part not moved: the drag distance must be finite" | "part not moved: invalid parameters: '<part>' placement must be finite" |
| turn by a ring drag | "part not turned: the drag angle must be finite" | "part not turned: invalid parameters: the turn angle must be finite" |
| `NaN` or `inf` typed in the bar | "part not moved: 'NaN' is not a finite number" ("not turned" for an angle) | the move and turn texts of the two rows above |
| quarter-turn buttons of the WCS and Model pages | none: the draft was rewritten | the WCS and Model texts above |
| stock yaw | none: "stock set" | "stock not set: invalid parameters: rotation angles must be finite" |
| vise, plate, accessory, profile fixture yaw | none: "placed ..." | "vise not placed: ", "plate not placed: ", "accessory not placed: " or "profile fixture not placed: ", then "invalid parameters: rotation angles must be finite" |

**Pins.** `setups/finite_placement.rs`:
`set_wcs_refuses_a_non_finite_origin_or_rotation`,
`move_model_refuses_a_non_finite_placement`,
`move_fixture_refuses_a_non_finite_placement`,
`turn_fixture_refuses_a_non_finite_angle_or_a_fourth_axis`,
`insert_fixture_refuses_a_non_finite_datum_pick`,
`set_sheet_job_refuses_a_non_finite_or_an_out_of_range_job`; and
`commands::angles::tests::{a_non_finite_degree_is_refused_and_never_lands_as_identity,
a_non_finite_turn_or_a_fourth_axis_is_refused}`. `angles::tests::
a_non_finite_degree_is_refused_and_never_lands_as_identity` also asserts
that the builder alone returns the identity, so the guard's reason is in
the test.

The field seam's own pin is
`egui_app::tests::numeric_commit::a_non_finite_number_never_commits_from_any_field`
(new here: `NaN`, `inf`, `-inf` and `infinity` in the plain, unit and feed
shapes of the field), beside the existing
`invalid_numeric_commit_names_refusal_and_keeps_previous_value`.

**Cost to change later.** Small. The law is one 40-line app module; a
page that needs a new entry point asks it, and the two builders stay as
they are.
