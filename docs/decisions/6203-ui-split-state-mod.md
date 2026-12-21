## #6203 - UI: split state.rs and egui_app/mod.rs along their domain seams

**Decided:** `crates/ui/src/state.rs` drops from 4979 to 2842 lines. Ten domains
move out as they are, each into a sibling `state_<domain>.rs` that `#[path]`
declares, as the older state seams are:

- the pane drafts (`state_ui_drafts.rs`)
- the tool draft (`state_tool_ui.rs`)
- the Geometry chips and their ring helpers (`state_geo_chips.rs`)
- the view-side types and targets (`state_view_types.rs`)
- `State::new` and its `Default` (`state_new.rs`)
- the pane mirroring and param edits (`state_sync.rs`)
- the eye lists and camera framing (`state_visibility.rs`)
- the AI chat seam (`state_ai.rs`)
- the theme switcher (`state_theme.rs`)
- project open, the title and posting (`state_project_open.rs`)

`crates/ui/src/egui_app/mod.rs` drops from 518 to 404 lines. 59 test-suite
declarations move to the test-only registry `egui_app/suites.rs`. The
`source_size` budgets drop to 2_842 and 404, and the 11 new files join its
400-line list.

**Why:** these are whole domains with no item split in two. Paths stay the
same, because each moved `pub` type is re-exported with `pub use`. The only
other code change is `pub(super)` on five moved private methods that
`state.rs` and the sibling seams still call: `frame_all`, `open_project_path`,
`reset_for_open`, `post_program_path` and `reset_document_work`. That is the
scope they had before the move.

**Kept in place:**

- In `state.rs`:
  - the `CommandKind` enum (~785 lines), the `State` struct's fields (~628)
    and the `run_action` match (~880). None of these can move without a
    redesign. That redesign is the follow-up if `state.rs` should reach 400
    lines.
  - the shared helpers `timed_import_status`, `file_label`, `titled` and
    `quat_yaw_deg`, which sibling seams import as `super::...`.
- In `mod.rs`, these test suites stay declared:
  - `dialog_tests`, `fixture_plate_tests`, `post_dialog_keys_tests` and
    `sinker_machine_tests`. Other suites name their `pub(super)` helpers as
    `crate::egui_app::<suite>`, and moving them would have meant widening
    those helpers.
  - `heights_tests`, `thread_hand_tests`, `rest_pocket_tests` and
    `field_focus_tests`. Each declares child modules, which the plan's rule
    keeps out of a `#[path]` registry.
  - `tests`, `test_harness` and `gpu_test_lock`, which other code names by
    path.

**Dropped:** regrouping the production page modules of `egui_app` under new
parent modules. It would change the `super::` paths in about 150 page files
for a split that the module list alone does not need.

**Cost to change later:** low. Each seam is a whole file. Moving a seam back,
or splitting one further, is a cut-and-paste with its `mod` line.
