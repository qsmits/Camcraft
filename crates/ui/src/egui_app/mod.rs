//! The egui shell (M1.4.2 migration), selected with `--ui egui`.
//!
//! Graduated from the M1.4.1 spike binary: `shell` runs the loop, `world`
//! collects the scene through the shared `crate::interact` law and holds the
//! demo seed, `theme` carries the color tokens, `painted` is the draw-list
//! port (ribbon cells, tree rows), `panes` holds the keyboard layer and the
//! painted ribbon and browser (M-b), and `pages` the property pages (M-c).
//! Since M-d the window opens on a plain empty document - `world::seed` is
//! what the harnesses and the headless proof call directly. Since M-e the
//! viewport takes pointer gestures: `shell`'s viewport panel drives the same
//! `crate::interact` pick, hover and camera functions the imgui shell does,
//! from egui's own input state. Since M-f the surfaces here fire commands
//! through the shared `crate::actions` layer - the entry every surface,
//! here and (until it retired) on the imgui side, calls - so the effects
//! live once. At M-g imgui retired and this is the shell
//! (docs/spike-egui-go-no-go.md, migration law); the generators, commands
//! and persistence underneath were shared and untouched throughout. Since
//! M1.5 the viewport wears its corner furniture - `viewport_hud` hosts the
//! kit's view compass (#5963), the hud layout and the nav bar, and
//! keeps the gesture-eating rule (a press on the furniture arms nothing)
//! in one place.
//! Provenance: our own code, from our own spike.

// pub(crate) for its own unit tests and the shell's init path: the M4.2
// GPU backend pick - parse, honest fallback chain, adapter log line.
// frame_rate is wasm-safe (camcraft_app::clock) and `state.rs` holds it.
pub(crate) mod frame_rate;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod frame_watch;
pub(crate) mod gpu;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod gpu_init;
pub(crate) mod gpu_select;
// pub: the M6.1 D readability golden reads it beside the two built-in
// columns, and `theme::visuals` + `theme_files::parse` + `painted`'s
// glyph tint are the consumers (ratio, on-fill, the follow law, the gate).
// #4394: the module lives in the UI kit crate; the old path stays.
pub use camcraft_ui_kit::contrast;
mod boundary;
mod browser_open;
mod debug_info;
mod donate;
mod gcode_highlight;
mod gcode_view;
pub(crate) mod operation_graph; // #7534: the Operation graph dock panel (View > Panels).
mod pick_button;
mod report; // #1696: the Report door - the new-issue form window and its screenshot.
mod report_scrub; // #2744: the shared report names each path by its last component only.
mod status_alert;
mod stock_info;
// #2384: the Home button and the recent projects start page.
pub(crate) mod home;
mod tips;
// #2428: top-band Settings dropdown and startup update-available notice.
mod settings_about;
mod settings_drop;
pub(crate) mod settings_graphics;
pub(crate) mod settings_moved;
// #7382: the DEBUGGING V2 PATHS row (planner v1 / v2).
pub(crate) mod settings_planner;
// #5957: a Settings row as the kit's settings search sees it.
mod settings_rows;
pub(crate) mod settings_toolbar;
// #7549: the mouse mappings shared with SolidCraft, and their page.
mod settings_navigation;
pub(crate) mod settings_window;
// #4563: the UI scale (egui zoom) and its keys.
mod dxf_drop;
mod dxf_units_dialog;
mod engrave_text;
mod machine_page;
mod op_source;
mod stock_axis_rows;
mod stock_page;
mod stock_profiles;
mod stock_quick_op;
mod stock_text;
mod tool_list_page;
pub(crate) mod ui_scale;
mod update_notice;
// pub: M13.4's ColorVision layer - the viewport, the traced stock and
// the overlay lines read the palette; `cvd` is its maths.
mod app_icon;
pub mod colorvision;
mod colorvision_ground;
pub mod cvd;
mod finish3d_boundary_row;
pub(crate) mod finish3d_spacing_row; // #6371: the 3D Finish Parallel spacing note.
mod finish3d_stepdown_row;
pub mod ground_ink;
mod icons;
pub(crate) mod layout;
mod load_field;
mod op_icons;
mod pass_start_row;
pub(crate) mod post_dialog;
pub(crate) mod post_dialog_tabs;
mod post_options;
mod post_pick;
pub(crate) mod post_process_window; // #6571: the Post process window.
mod post_script_options;
mod program_info;
mod tool_icons;
mod unread_file;
pub mod window_chrome;
pub(crate) mod workspace; // #5228: the workspace layout seam - the only home of the dock engine. // #1531: the 3D Finish Waterline's stepdown row.
// #2339: the Panel setups window (save, load and delete dock arrangements).
mod panel_setups;
// pub(crate): `State::machine_editor` names its draft type (M3.3 C).
pub(crate) mod machine_editor;
mod machine_edm;
// #548: the sinker EDM section of the Machine window.
mod kit_rows;
mod kit_table;
pub(crate) mod library_view; // #6570: what the library pages share.
mod machine_edm_editor;
mod machine_grid;
mod machine_table;
// pub(crate) for the same reason: `State::post_refusal` names its type.
pub(crate) mod import_failure;
pub(crate) mod post_refusal;
// #5503: the Issues card (revD slice 10); pub(crate) for the workspace's pill.
pub(crate) mod error_text; // #867: the one copyable error widget.
pub(crate) mod issues_card;
pub(crate) mod machines_pane; // pub(crate): `State::machines_pane` (#287).
pub(crate) mod machines_window; // #6570: the Machines window (selection and setup of a machine).
// pub(crate) for `State::ai_chat` and its `WakeFn` (#1946).
pub(crate) mod ai_chat;
// pub(crate): `MachinesPane::editor` names its type (#383).
pub(crate) mod approach_page;
mod face_start_rows;
mod feeds_page;
mod hole_pick_row; // #6098: the Geometry tab's Pick holes row.
mod lead_page;
pub(crate) mod machine_axis_chain;
pub(crate) mod machine_file_editor;
mod offset_pick_rows;
pub(crate) mod op_tabs;
mod painted;
mod predrilled_page;
mod sim_steps;
mod spindle_row;
mod start_exit_rows;
mod turning_start_exit_rows;
// #5506: the Simulate playback card at the bottom of the view.
mod pages;
pub(crate) mod playback_card;
pub(crate) mod tree_state;
// #739: the WCS page, split out of pages.rs.
mod step_budget_row;
mod wcs_page;
// #1339: the model page's "Vouch for this mesh" row.
mod vouch_row;
// #1094: the stock page's raw-stock-only checkbox.
mod raw_stock_row;
mod stock_material_row;
// #3196: face a block to height from numbers.
mod stock_face_to_size;
// #371: the tool editor's Body section and its picking preview.
mod tool_body_assembly_page;
mod tool_body_lathe_page;
mod tool_body_page;
// #3894: the orbitable model view shared by the body page and the tool library window.
mod tool_model_view;
// #630: the tool editor's lathe orientation row.
mod tool_orientation_row;
// #894: the Thread operation's pitch and hand rows.
mod thread_page;
// #894: the thread mills' pitch and form rows.
mod tool_thread_mill_row;
// #1444: the undercut cutters' seeding and dovetail flank angle row.
mod tool_undercut_row;
// #3368: a chamfer mill's tip form and tip diameter rows.
mod tool_taper_tip_row;
// #3369: a form mill's preset list, number rows and pilot length.
mod tool_form_mill_row;
mod tool_hole_kind_row;
// #898: the tool editor's catalog rows (part number, vendor, ...).
mod tool_catalog_rows;
mod tool_settings;
// #3930: a saved tool's Properties summary and its "Edit in tool library" door.
mod tool_summary;
// #2014: the tool Properties' label-left property grid and its groups.
mod tool_settings_grid;
// #3892: the tool library window (U1 of #3663).
pub(crate) mod tool_library_dialog;
pub(crate) mod tool_preview;
// #890: the tool editor's per-material cutting data.
mod tool_cutting_rows;
mod tool_profile_page;
mod tool_turning_row;
// #2007/#3914: what the Properties tool preview draws, with the cutter outline memo.
mod tool_preview_inputs;
// #793: the built-in taper holder picker (#3930: the tool library window's assembly group).
mod tool_holder_picker;
// #93 slice 2: the Profile tab's drawn cutter, neck and shank.
mod setup_wcs_pick;
mod tool_cutter_page;
mod tool_cutter_params;
mod wcs_footer;
mod wcs_lathe_zero;
// #343: a setup's own node pages (settings, machine, post, fixtures, tools).
mod agie_inspection;
mod guided_setup;
mod setup_pages;
mod setup_post_page;
mod setup_rotary_page;
mod setup_settings_page;
// #5465: the WCS origin from the rotary pivot, under the rotary rows.
mod setup_rotary_pivot;
// #5465: one stated point's X/Y/Z rows (one command for each drag or typed number).
mod xyz_rows;
// #3592: the trunnion-mount rows of a setup's Machine page.
mod setup_trunnion_page;
// #509: one fixture's row on the Fixtures page, sized to the pane.
mod fixture_rows;
mod fixture_says;
mod fixtures_page;
// #561: the locate-in-fixture mate tools (Fixtures page and Model page).
mod locate_form;
// #326: the Setups page's part-alignment control.
mod setup_align_pick;
pub(crate) use {setup_align_pick::align_text, tree_menu::play_from};
// #330: the Setups page's lay-on-a-plane row.
#[cfg(test)]
mod fixture_menu_util; // the menu of an item
mod model_align_row;
mod setup_axis_pick;
mod setup_commit;
mod setup_home;
mod setup_home_fit;
mod setup_plane_pick;
mod tilt_pick_row; // #6918: the Tilted plane group's Pick a face row.
pub(crate) mod vise_card;
mod vise_facts;
pub(crate) use vise_facts::ViseFacts;
mod setup_orient_pick;
// #555: the Setups page's lay-on-three-points row.
mod setup_points_pick;
// #701: the Setups page's set-WCS-from-features role row.
mod wcs_pick_row;
// #316: the setup page's "relative to the previous setup" control.
mod setup_relative_pick;
mod setup_workholding_row;
// #3070: the guided sheet job checklist on the setup's Settings page.
mod setup_sheet_job_row;
// #4487: part-in-spindle mode and table stations on the setup's Settings page.
mod setup_part_in_spindle_row;
// The operation dialog, split out of `pages` with the property grid
// (user review 2026-11-06): the frame, the Geometry pick block, the
// params dispatcher and its kind-family pages, the shared widgets.
mod fields;
mod fields_search;
mod geo_page;
#[cfg(test)]
pub(crate) use boundary::hints as boundary_hints;
#[cfg(test)]
pub(crate) use geo_page::{click_selects_hint, edge_hint};
mod heights_page;
pub(crate) mod heights_row;
mod holes_page;
mod pockets_page;
#[cfg(test)]
pub(crate) use pockets_page::row_text as pockets_row_text;
mod model_holes_page;
#[cfg(test)]
pub(crate) use model_holes_page::row_text as model_holes_row_text;
mod probe_page;
// #670: the Plasma Profile's page.
mod plasma_page;
mod plasma_rules_page;
mod sheet_leads_page;
mod sheet_tabs_page;
mod waterjet_page;
// #4081: the Laser Profile's page.
mod laser_page;
// #4587: the Center Punch's page.
mod punch_page;
mod wire_page;
// #541: the Sinker Burn's fields.
mod sinker_page;
// #3333: the sinker kinds' Start point / Exit point groups.
mod sinker_pick_rows;
mod trochoid_page;
// #1444: the Slot Undercut kind's fields.
mod browser_setup_props;
mod contour_finish_rows;
mod deburr_page;
mod kind_editors;
mod mill2d_more_page;
mod mill2d_page;
mod undercut_page;
mod vcarve_page;
// #1815: 2D Pocket's "Rest machining" group on the Passes tab.
mod rest_pocket_page;
// #2884: 2D Adaptive's "Rest machining" group on the Passes tab.
mod mill3d_page;
mod multiaxis_deburr_page;
mod multiaxis_page;
pub(crate) mod op_page;
mod rest_adaptive_page;
// #144: macOS Cmd+Q / app-menu Quit routed through the guarded Quit.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod os_quit;
mod params_page;
mod rotary_page;
// #6463: Rotary Guided's fields (multiaxis_page.rs is at the line law).
mod rotary_guided_page;
// #8249: the rotary ball kinds' one "keep the cut off the tool's tip" choice.
mod off_tip;
mod thread_infeed_page;
mod turning_more_page;
mod turning_page;
// #107: Save / Don't Save / Cancel over unsaved changes.
pub(crate) mod kit_prompt;
// #5958: closable windows on the kit's `Window` frame.
mod kit_window;
mod unsaved_prompt;
// #5489: Switch / Cancel before a mode tab replaces the machine.
mod machine_mode_prompt;
// #1874: the length unit of a STEP file that states none.
pub(crate) mod step_units_prompt;
// #3608: Save As / Cancel / Overwrite when the project file changed.
mod file_drop;
mod overwrite_prompt;
mod panes;
mod recent_drop;
// #2950: dropped .mch and .cps files go to the machine and post lists.
mod setup_file_drop;
mod view_notices;
// #343: the browser tree, split from panes (rows / pane / operation menu).
pub(crate) mod browser_kit;
mod browser_kit_fonts;
mod browser_live;
mod browser_state;
pub(crate) mod browser_tree;
pub(crate) mod tree_rows;
// #155: Pause / Home entry rows and their menu.
mod browser_menu;
mod browser_models;
mod browser_pane;
pub(crate) mod browser_stock_dims;
pub(crate) mod fixture_menu;
mod model_group_menu;
mod model_group_page;
mod tree_entry;
mod tree_menu;
// #339 slice 6: the fixture library's Save / Insert dialogs.
pub(crate) mod fixture_accessory_dialog;
mod fixture_accessory_rows;
pub(crate) mod fixture_library_dialog;
mod fixture_modvise_rows;
pub(crate) mod fixture_plate_dialog;
mod fixture_plate_rows;
mod fixture_profile_dialog;
mod fixture_profile_rows;
pub(crate) mod fixture_vise_dialog;
pub(crate) mod shell;
// #31: the winit window, loop and per-frame draw - native only; the
// browser build keeps `shell` (the shared frame) and refuses `run` below.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod shell_window;
// #31: the browser shell - eframe's web runner over a canvas; wasm32 only.
#[cfg(target_arch = "wasm32")]
pub(crate) mod shell_web;
// #31: the 3D pass and repaint law both shells share.
pub(crate) mod scene_gate;
pub(crate) mod view_pass;
// #5354: the view under the cards - the visible view's lens in the ground.
pub(crate) mod view_lens;
// pub past egui_app from M6.1 C: the switcher's resolution seam
// (state.rs) installs the live table, the format tests read the
// columns beside their parser, and every draw site already read
// `current()` through this module.
pub mod theme;
// pub: the M6.1 B format tests read it straight, and stage C's
// switcher is the next reader (discover -> cache -> apply).
pub mod theme_files;
// pub(crate) past egui_app: the crate-level law tests read the scene
// digest straight (the imgui panels' fold checks moved there at M-g), and
// the view cube's pick law straight.
pub(crate) mod display_menu;
pub(crate) mod move_handles;
pub(crate) mod nav_input;
pub(crate) mod nav_presets;
pub(crate) mod turn_handles;
pub(crate) mod viewport_bar;
pub(crate) mod viewport_hud;
pub(crate) mod viewport_layout;
pub(crate) mod viewport_touch;
pub(crate) mod viewport_trackpad;
// #5231 (revD slice 5): the hint line under the Display pill and the
// heights key card at the view's top-left.
pub(crate) mod heights_key;
pub(crate) mod viewport_hint;
pub(crate) mod viewport_toolbar;
pub(crate) mod viewport_toolbar_glyphs;
// #5505 (revD slice 11): the move-type key card, same place as the heights key.
pub(crate) mod move_key;
pub(crate) mod world;
mod world_verts;

#[cfg(test)]
pub(crate) mod test_harness;
#[cfg(test)]
mod tests;
// #6203: the egui_app test suites' registry, split out of this file.
#[cfg(test)]
mod suites;
// #6203: suites whose helpers other suites name as egui_app::<suite> stay here.
#[cfg(test)]
mod dialog_tests;
#[cfg(test)]
mod field_focus_tests;
#[cfg(test)]
mod fixture_plate_tests;
#[cfg(test)]
mod gpu_test_lock;
#[cfg(test)]
mod heights_tests;
#[cfg(test)]
mod post_dialog_keys_tests;
#[cfg(test)]
mod rest_pocket_tests;
mod setup_stock_pick;
#[cfg(test)]
mod sinker_machine_tests;
#[cfg(test)]
mod thread_hand_tests;

mod entry;
pub use entry::run;
