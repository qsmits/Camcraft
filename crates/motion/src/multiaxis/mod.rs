//! Simultaneous-axis finishing kinds - the 5-axis freeform trio of
//! stage C (contour, parallel, swarf, all posing from the SURFACE
//! NORMAL through `tilt`), the ruled swarf reads of stage D
//! (`ruling`), and the rotary family of stage E (`axis` + `rotary`
//! for the finishing pair, `rotary_offset` for the rough ladder, all
//! posing from the RADIAL of a fitted axis of revolution), and the
//! stamped pocket ladder of stage E3 (`rough`: the prismatic rough in
//! freeform ground, posed by the same normal law as the finishing
//! trio), and the drive-curve contour of stage J (`curve`: the pass
//! that walks the caller's picked chains, resting the ball on the
//! vertex's own fan of planes).
//!
//! Where stage B kept the tool vertical and moved the PART (3+2
//! indexing through a tilted frame), these kinds keep the PART still
//! and move the TOOL AXIS: every CL move carries the direction the
//! spindle points, computed from the surface it is cutting. They
//! share the lean law in `tilt`, the pass that stamps an axis onto a
//! finished path in `stamp`, and the ball-end contact geometry
//! (`crate::finishing3d::support`); all ride stage A's axis-stamped
//! path builder. `linalg` holds the eigen and solve kernels the
//! fits are written from.
//!
//! Provenance: lead/lag/side-tilt angle definitions and level/parallel
//! 5-axis patterns from public multi-axis milling literature (ISO
//! 10791-10 test-part tradition, standard CAM manuals); rotary
//! axis-of-revolution detection from the published normal-concurrency
//! law; written from those sources and our own design notes only.

mod avoid;
#[cfg(test)]
mod avoid_tests;
pub mod axis;
mod axis_consensus;
pub mod axis_helix;
mod axis_point;
mod axis_poles;
mod axis_refine;
mod axis_robust;
pub mod axis_stated;
pub mod contour5d;
mod curv;
pub mod curve;
mod curve_leave;
mod curve_links;
mod curve_walk;
pub mod deburr_axis;
#[cfg(test)]
mod deburr_axis_tests;
mod deburr_clear;
mod deburr_obstacle;
mod deburr_params;
mod deburr_pose;
mod deburr_region;
mod deburr_ride;
mod deburr_runout;
mod deburr_station;
mod deburr_unreached;
mod entry_ramp;
mod facet_clip;
pub mod flow;
mod linalg;
pub mod parallel5d;
mod radial;
mod radial_band;
pub mod radial_drop;
#[cfg(test)]
mod radial_drop_tests;
mod radial_guard;
pub mod rotary;
pub mod rotary_bar;
mod rotary_ends;
mod rotary_flow;
mod rotary_flow_checks;
mod rotary_flow_closure;
mod rotary_flow_cross;
mod rotary_flow_emit;
mod rotary_flow_family;
mod rotary_flow_flat;
mod rotary_flow_frame;
mod rotary_flow_guard;
#[cfg(test)]
mod rotary_flow_guard_piece_tests;
mod rotary_flow_guard_sweep;
#[cfg(test)]
mod rotary_flow_guard_tests;
mod rotary_flow_helix;
mod rotary_flow_ladder;
pub mod rotary_offset;
mod rotary_offset_column;
mod rotary_offset_entry;
mod rotary_offset_tool;
mod rotary_seam;
mod rotary_seam_angle;
mod rotary_seam_cut;
mod rotary_sheet;
mod rotary_uncut;
mod rotary_uncut_surface;
pub mod rough;
mod stamp;
mod stamp_between;
mod stamp_emit;
mod stamp_flank;
#[cfg(test)]
mod stamp_notes_tests;
mod stamp_pose;
mod stamp_rapid;
mod stamp_rise;
mod stamp_sweep;
#[cfg(test)]
mod stamp_tests;
mod stamp_twist;
#[cfg(test)]
mod stamp_twist_tests;
// #7471: the ladder's run, shared by Rotary Flow and Rotary Guided.
mod rotary_ladder_run;
// #7574: the stepdown's air read by station with the whole tool, and
// the level above's own cuts under a lead or a lag.
mod rotary_flow_pair;
mod rotary_flow_pass;
#[cfg(test)]
mod rotary_flow_pass_tests;
mod rotary_flow_plan;
mod rotary_flow_probe;
mod rotary_flow_ramp;
mod rotary_flow_sense;
mod rotary_flow_set;
mod rotary_flow_spiral;
mod rotary_flow_style;
mod rotary_flow_unwrap;
mod rotary_ladder_field;
mod rotary_ladder_trace;
mod rotary_ladder_wind;
// A stepdown level of the spiral link styles: one held curve.
mod rotary_flow_wind;
mod rotary_guided;
mod rotary_guided_band;
mod rotary_guided_extent;
mod rotary_guided_family;
mod rotary_guided_fold;
mod rotary_guided_ladder;
mod rotary_guided_link;
mod rotary_guided_pass;
mod rotary_guided_ridge;
mod rotary_guided_scan;
// #7523 slice 3: Rotary Guided with a flat end mill or a bull nose.
mod retip;
mod rotary_guided_shaped;
mod rotary_guided_stop;
mod rotary_guided_twist;
mod rotary_lead;
mod rotary_lead_column;
mod rotary_lead_drive;
mod rotary_lead_posed;
mod rotary_leave;
mod rotary_links;
mod rotary_parallel_wrap;
pub mod rotary_pick;
mod rotary_side_column;
#[cfg(test)]
mod rotary_side_column_tests;
pub mod rotary_side_drop;
#[cfg(test)]
mod rotary_side_drop_tests;
mod wrap_exit;
// #7523: Rotary Parallel with a flat end mill or a bull nose.
mod rotary_parallel_shaped;
mod rotary_parallel_shaped_march;
mod rotary_parallel_shaped_refuse;
mod rotary_shaped_body;
mod rotary_shaped_cull;
pub mod rotary_shaped_drop;
mod rotary_shaped_geom;
mod rotary_shaped_grid;
mod rotary_shaped_letters;
mod rotary_shaped_sweep;
// #7523 slice 2: Rotary Flow with a flat end mill or a bull nose.
mod rotary_contour_rest;
mod rotary_contour_ring;
mod rotary_contour_rings;
mod rotary_flow_letters;
mod rotary_flow_shaped;
// #7470: the radial stepdown's levels and air test.
mod rotary_avoid;
pub mod rotary_keepout;
mod rotary_ladder;
mod rotary_parallel_dense;
mod rotary_parallel_ladder;
pub mod ruling;
pub mod stamp_link;
mod stamp_slide;
mod stamp_split;
pub mod swarf;
pub mod tilt;
mod twist;
mod upright_tilt;

pub use avoid::Shank;
pub use contour5d::{contour5d, contour5d_seamed};
pub use curve::{CurveParams, LeaveStock, contour_curve, contour_curve_in};
pub use deburr_axis::{
    AxisDeburrParams, MAX_TILT_CAP_DEG, multiaxis_deburr, multiaxis_deburr_with_obstacles,
};
pub use deburr_obstacle::{DeburrBand, DeburrObstacle};
pub use deburr_params::{STEEL_BANDS_CAP, SteelBands};
pub use deburr_pose::DeburrAxisMode;
pub use flow::{flow3d, flow5d};
pub use parallel5d::{parallel5d, parallel5d_seamed};
pub use radial::RadialHeights;
pub use rotary::{
    rotary_contour, rotary_contour_radial, rotary_contour_stated, rotary_parallel,
    rotary_parallel_in, rotary_parallel_over, rotary_parallel_over_stated, rotary_parallel_radial,
};
pub use rotary_bar::{revolved_bar, revolved_bar_stated};
pub use rotary_contour_rings::rotary_contour_rings;
pub use rotary_flow::{RotaryFlowParams, RotaryLinkStyle, rotary_flow};
pub use rotary_flow_closure::{closure_notes, densify_sides};
pub use rotary_flow_pair::side_turns;
pub use rotary_flow_shaped::rotary_flow_shaped;
pub use rotary_guided::{ROTARY_GUIDED_MAX_PASSES, RotaryGuidedParams, rotary_guided};
pub use rotary_guided_ladder::{
    rotary_guided_held_level, rotary_guided_ladder, rotary_guided_ladder_avoiding,
    rotary_guided_levels,
};
pub use rotary_guided_link::RotaryGuidedLinks;
pub use rotary_guided_shaped::{GuidedShapedOptions, rotary_guided_shaped};
pub use rotary_lead::RotaryLead;
pub use rotary_lead_posed::{rotary_lead_posed, rotary_lead_posed_avoiding};
pub use rotary_leave::{
    check_leave, lay_down, leave_note, rotary_flow_leave, rotary_guided_leave,
    rotary_parallel_leave,
};
pub use rotary_leave::{rotary_guided_leave_avoiding, rotary_parallel_leave_avoiding};
pub use rotary_parallel_shaped::{ShapedOptions, rotary_parallel_shaped};
pub use rotary_parallel_wrap::{
    freeform_line, rotary_parallel_wrap, rotary_parallel_wrap_avoiding, rotary_parallel_wrap_leave,
};
pub use rotary_shaped_drop::ShapedCutter;
pub use rough::{multiaxis_rough, multiaxis_rough_prev};
// #7407: the rotary finishes kept clear of 'Do not touch' items.
pub use rotary_avoid::{rotary_guided_avoiding, rotary_parallel_over_stated_avoiding};
pub use rotary_flow::rotary_flow_over;
pub use rotary_flow_ladder::{
    AirRead, Levels, rotary_flow_held_level, rotary_flow_ladder, rotary_flow_ladder_after,
    rotary_flow_ladder_by, rotary_flow_levels, rotary_flow_levels_after, rotary_flow_levels_by,
};
pub use rotary_ladder::{Ladder, MAX_LEVELS, allowances, check_ladder, level_floors};
pub use rotary_ladder_field::PriorCut;
pub use rotary_ladder_wind::DIVE_WORDS;
pub use rotary_offset::{
    rotary_offset, rotary_offset_developed, rotary_offset_in, rotary_offset_radial,
    rotary_offset_stated,
};
pub use rotary_offset_column::ToolColumn;
pub use rotary_offset_tool::rotary_offset_stated_tool;
pub use rotary_parallel_ladder::{
    ParallelJob, rotary_parallel_held_level, rotary_parallel_ladder, rotary_parallel_levels,
};
pub use stamp_link::{LINK_TURN_DEG, guard_turns, link_swings};
pub use stamp_rapid::rapid_in_air;
pub use swarf::{swarf5d, swarf5d_advanced};
pub use tilt::{AxisControl, command_axis};
pub use upright_tilt::{holder_tilt_refusal, upright_tilt, upright_touch};
