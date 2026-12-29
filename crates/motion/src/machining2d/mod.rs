//! 2D machining generators: region + parameters in, CL path out.
//!
//! Provenance: serpentine facing, offset contouring, zigzag and waterline
//! pocketing, stadium slotting rows and engraved trace paths are textbook
//! CAM strategies as described in machine-tool handbooks and published CAM
//! literature; the arc fitter is the classic three-point circle with a
//! two-sided sagitta bound (geometry handbooks, e.g. Farin's curves and
//! surfaces primer); turning-point blends are RS-274 / ISO 6983 G2/G3
//! path filleting (general machining knowledge), and the contour /
//! pass-link corner fillets the classical circle tangent to two lines. Every number (parameter model, entry/exit overruns,
//! snap rules) is ours. Pure module: no flecs, no
//! world access - the command layer resolves geometry into regions, this
//! module only cuts them.
//!
//! Prime Directive: parameters are validated before any geometry is
//! touched; impossible shapes return `GenError` (or a clean empty result
//! where the plan says collapse means empty), never a partially linked
//! path. Every returned path is chained, finite, and posts real motion.

mod adaptive;
mod adaptive_avoid;
mod adaptive_helix_pitch;
mod adaptive_method;
mod adaptive_pick;
mod adaptive_predrilled;
mod adaptive_troch;
mod adaptive_troch_check;
mod adaptive_troch_clean;
mod adaptive_troch_lanes;
mod adaptive_troch_level;
mod adaptive_troch_slice;
mod adaptive_v2;
mod air_entry;
mod arc_biarc;
mod arc_cross;
mod arc_leads;
mod arc_proof;
mod arc_side;
mod arc_sweep;
mod arc_touch;
mod arcs;
mod axial_entry;
mod blend;
mod blend_cross;
mod bore;
mod bore_core;
mod bore_helix;
mod chamfer;
mod chamfer_body;
mod chamfer_body_walls;
mod chamfer_open;
mod chamfer_ride;
mod chamfer_side;
mod chamfer_wall;
mod chord_clear;
mod circular;
mod circular_helix;
mod contour;
mod contour_arc_lane;
mod contour_auto;
mod contour_avoid;
mod contour_avoid_clip;
mod contour_avoid_emit;
mod contour_avoid_open;
mod contour_avoid_piece;
mod contour_avoid_start;
mod contour_avoid_stay;
mod contour_avoid_stock;
mod contour_avoid_whole;
mod contour_band;
mod contour_band_column;
mod contour_band_start;
mod contour_bore;
mod contour_bore_chord;
mod contour_bore_helix;
mod contour_chain;
mod contour_chain_room;
mod contour_comp;
mod contour_comp_open;
mod contour_comp_open_geom;
mod contour_comp_pick;
mod contour_comp_room;
mod contour_depth;
mod contour_dive_open;
mod contour_entry;
mod contour_entry_arc;
mod contour_finish;
mod contour_limit;
mod contour_link;
mod contour_new_column;
mod contour_params;
mod contour_part_gap;
mod contour_parts;
mod contour_pass_floor;
mod contour_peck;
mod contour_region;
mod contour_ridge;
mod contour_ring_link;
mod contour_run_offset;
mod contour_run_pick;
mod contour_run_side;
mod contour_run_stock;
mod contour_start;
mod contour_start_reach;
mod contour_stay_default;
mod contour_stay_ramp;
mod contour_step;
mod contour_stock_start;
mod contour_tab_at;
mod contour_tab_hop;
mod contour_tab_ride;
mod contour_v2;
mod contour_wall_ramp;
mod contour_way_cut;
mod contour_whole;
mod contour_whole_fence;
mod contour_whole_finish;
mod contour_whole_gap;
mod contour_whole_reach;
mod contour_whole_say;
mod contour_whole_slice;
mod corner_relief;
mod corner_relief_spur;
mod cross_prior;
mod cut_column;
mod descent;
mod descent_dive;
mod descent_helix;
mod descent_pass_room;
mod descent_xy;
mod edge_trace;
mod edge_trace_geom;
mod entry_warn;
mod equal_steps;
mod face;
mod face_entry;
mod face_flat;
mod face_holes;
mod face_keep;
mod face_raster;
mod face_rows;
mod face_stage;
mod fillet;
mod fillet_arc;
mod fillet_tally;
mod gen_error;
mod ghost;
mod helix_apart;
mod kernel_budget;
mod kernel_parts;
mod kernel_region;
mod ladder_links;
mod lead_ext;
mod lead_fit;
mod lead_seam;
mod level_flanks;
mod level_order;
mod level_rings;
mod level_walks;
mod levels;
mod link_proofs;
mod microlift;
mod offset_picks;
mod offset_v2;
mod pass_start;
mod pocket;
mod pocket_avoid;
mod pocket_avoid_level;
mod pocket_emit;
mod pocket_hsm;
mod pocket_hsm_start;
mod pocket_hsm_thin;
mod pocket_plan;
mod pocket_seat;
mod pocket_strategy;
mod pocket_troch;
mod pocket_v2;
mod pocket_zigzag;
mod predrilled;
mod rest2d;
mod rest_anchor;
mod rest_entry;
mod rest_prior;
mod rest_prior_adaptive;
mod rest_rings;
mod ring;
mod ring_chain;
pub mod ring_feed;
mod ring_fill;
mod ring_links;
mod ring_side;
mod seam_arc;
mod sketch_trace;
mod slot_along;
mod slot_band;
mod slot_ends;
mod slot_lap;
mod slot_path;
mod slot_picks;
mod slot_predrilled;
mod slot_room;
mod slot_round;
mod slot_turns;
mod slots;
mod start_plane;
mod tab_above;
mod tab_band;
mod tab_bridge;
mod tab_clear;
mod tab_kerf;
mod tab_leads;
mod tab_lift;
mod tab_round;
mod thread_depth_law;
mod thread_exit_law;
mod thread_lead_law;
mod thread_mill;
mod thread_passes;
mod thread_ride;
mod thread_step;
mod trace_avoid;
mod trace_picks;
mod trochoid_air;
mod trochoid_bore;
mod trochoid_level;
mod trochoid_loops;
mod trochoid_reach;
mod trochoid_slot;
mod trochoid_v2;
mod trochoid_v2_check;
mod undercut;
mod undercut_reach;
mod unreached;
mod v2_links;
mod v2_shared;
mod vcarve;
mod vcarve_axis;
mod vcarve_faces;
#[cfg(test)]
mod vcarve_faces_tests;
mod vcarve_reach;
mod vcarve_source;
#[cfg(test)]
mod vcarve_source_tests;
mod vcarve_walk;
mod waterscan;

#[cfg(test)]
#[allow(unused_imports)]
use {
    arcs::*, bore::*, chamfer::*, circular::*, contour::*, face::*, levels::*, pocket::*, ring::*,
    slots::*, thread_mill::*, waterscan::*,
};
#[cfg(test)]
mod bore_core_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod thread_depth_tests;
#[cfg(test)]
mod thread_exit_tests;
#[cfg(test)]
mod thread_feed_tests;
#[cfg(test)]
mod thread_lead_tests;
#[cfg(test)]
mod thread_pass_tests;
#[cfg(test)]
mod thread_starts_tests;
#[cfg(test)]
mod thread_tests;

pub use crate::approach::OUTSIDE_AIR_REFUSAL;
pub use crate::links::{Link, Links};
pub(crate) use adaptive::PLAN_SAG;
pub use adaptive::{
    REST_HELD_BACK_NOTE_PREFIX, REST_STOCK_FILM, RestStock, StockFloor, rest_adaptive,
    rest_held_back_move, rest_levels,
};
pub use adaptive_avoid::{
    adaptive_spiral_avoid, adaptive_spiral_avoid_on, adaptive_spiral_avoid_picked_on,
    adaptive_trochoidal_avoid,
};
pub use adaptive_method::AdaptiveMethod;
pub use adaptive_troch::{AdaptiveTrochParams, adaptive_trochoidal, adaptive_trochoidal_with};
pub use adaptive_troch_check::{
    CLEANUP_ENGAGEMENT_NOTE_PREFIX, cleanup_engagement_exceeded, cleanup_engagement_move,
    cleanup_engagement_note,
};
pub(crate) use adaptive_troch_level::{
    TrochLevel, WHO_3D, plan_troch_level, refusal_text as troch_refusal_text,
};
pub use adaptive_v2::{V2_ADAPTIVE, V2_LOAD_TOLERANCE, adaptive_v2, adaptive_v2_settings};
pub(crate) use arc_side::area_left;
pub use arcs::{ARC_FIT_TOL, Seg, fit_arcs, fit_arcs_sided};
pub use blend::MIN_BLEND_RADIUS;
pub use bore::{BoreHole, BoreParams, bore, bore_carried, bore_started, bore_started_ranges};
pub use bore_core::{
    bore_core_gap, bore_floor_reach, bore_leaves_core, cutting_radius_at, max_bore_diameter,
};
pub use bore_helix::{
    BoreStrategy, MAX_HELIX_ANGLE_DEG, helical_entry_refusal, helical_pass_start_refusal,
    helix_leaves_core, max_helix_bore_diameter, min_helix_bore_diameter_no_center_cut,
};
pub use chamfer::{ChamferParams, chamfer, chamfer_picked, chamfer_with_tolerance};
pub use chamfer_body::ChamferBody;
pub use chamfer_open::{
    chamfer_open_runs, chamfer_open_runs_on_edges, chamfer_open_runs_with_body,
};
pub use chamfer_ride::{
    partial_loop_note as chamfer_partial_loop_note, ride_loops as chamfer_ride_loops,
    ride_loops_with_note as chamfer_ride_loops_with_note, wall_lean as chamfer_wall_lean,
};
pub use circular::{
    CIRCULAR_PICK_Z_UNREAD, CircularParams, CircularPicks, CircularV2Job, V2_CIRCULAR, circular,
    circular_picked,
    circular_v2::bore_v2::{BoreV2Job, HoleFacts, V2_BORE, bore_v2, bore_v2_settings},
    circular_v2::circular_v2,
    circular_v2_settings,
};
pub use contour::{
    ContourParams, Lead, Side, contour, contour_on_bodies, contour_on_part, contour_on_picked,
};
pub use contour_auto::{AUTO_BAND, AUTO_PROBE_DZ, AutoSide, auto_side};
pub use contour_avoid::{
    contour_avoid, contour_on_bodies_avoid, contour_on_part_avoid, contour_on_picked_avoid,
};
pub use contour_avoid_open::{
    contour_along_chain_avoid, contour_along_sided_chain_avoid, contour_open_run_avoid,
    contour_open_run_sided_avoid,
};
pub use contour_avoid_whole::contour_whole_bodies_with_avoid;
pub use contour_chain::{contour_along_chain, contour_along_sided_chain};
pub use contour_chain_room::{
    SidedWall, sided_chain_path_clear, sided_chain_ride_clear, sided_chain_simple,
    sided_wall_resolves,
};
pub use contour_comp_open::open_wall_at_leave;
pub use contour_finish::{
    BandKind, ContourFinish, MAX_CONTOUR_SPRING_PASSES, MAX_FINISH_PASSES, PickedPart, RadialBand,
    contour_finish_bands, contour_finish_each, contour_finish_rings_runs, finish_feed_refusal,
    finish_schedule,
};
pub use contour_limit::{Confined, confine_to_limit};
pub use contour_link::DEFAULT_LEVEL_RAMP_ANGLE;
pub use contour_params::{
    MAX_STOCK_TO_LEAVE_MM, stock_to_leave_refusal, tab_depth_refusal, wall_stock_refusal,
};
pub use contour_parts::{ClosedChain, FirstPass, closed_contour, closed_first_passes};
pub use contour_run_offset::{
    SideOffset, bridged_mouth_note, offset_run_side, offset_run_side_bridging,
};
pub use contour_run_side::{SectionAt, contour_open_run};
pub use contour_run_stock::contour_open_run_sided;
pub use contour_tab_at::{door as tab_positions_refusal, not_here as tab_positions_not_here};
pub use contour_tab_ride::TAB_RIDE_LIFT;
pub use contour_v2::{ContourJob, V2_CONTOUR, V2_NOT_ROUGHED, WallPass, contour_v2};
pub use contour_whole::{contour_whole_bodies, contour_whole_bodies_with};
pub use contour_whole_finish::contour_finish_whole;
pub use corner_relief::{
    CornerRelief, CornerReliefChoice, CornerReliefKind, CornerReliefOverride, CornerReliefPlan,
    InsideCorner, ResolvedRelief, TBoneDirection, capsule_region, inside_corners,
    plan_corner_reliefs,
};
pub use corner_relief_spur::pocket_relief_plan;
pub use edge_trace::{EdgeKeep, EdgeSide, EdgeTraceParams, edge_trace};
pub use entry_warn::{
    ENTRY_STAND_IN_NOTE, PLUNGE_INTO_STOCK_NOTE, STAND_IN_DIVE_NOTE, entry_stand_ins,
    entry_warnings, is_entry_stand_in, is_stand_in_dive,
};
pub use equal_steps::{cut_levels_for, equal_stepdown, ladder_stepdown};
pub use face::{
    FaceKeep, FaceParams, GenError, MAX_PASSES, face, face_led, face_over, face_over_kept,
    face_picked,
};
pub use face_entry::{AIR_MARGIN, air_lead};
pub use face_flat::{FlatRest, face_flat_rest};
pub use face_holes::FaceHoles;
pub use face_rows::{face_stepover_clears, stated_reach};
pub use fillet::{Legal, fillet_corners};
pub use fillet_tally::{FilletTally, corner_arc_radius, fillet_floor};
pub use ghost::Ghost;
pub use kernel_budget::{
    BYTES_PER_VERTEX, SCRATCH, SCRATCH_BUDGET, ScratchBudget, item_bytes as kernel_item_bytes,
};
pub use kernel_parts::{
    PARTS_CANCELLED, PARTS_PANICKED, ThreadedParts, WINDOW_PER_THREAD,
    ring_guide as kernel_ring_guide,
};
pub use kernel_region::{
    bounds_of as kernel_bounds_of, contour_material, pocket_region as kernel_pocket_region,
    pocket_selection as kernel_pocket_selection, selection_of_area, selection_of_picks,
};
pub use level_rings::{level_ring_plan, level_ring_plan_links};
pub use levels::{cut_levels, cut_levels_under};
pub use offset_picks::{OFFSET_PICK_Z_UNREAD, offset_picked_on};
pub use pass_start::{
    PASS_START_NOTE, PASS_START_REST_NOTE, PASS_START_ZIGZAG_NOTE, PassStart, StartSide, advised,
    entry_advice, pass_start_fallbacks, uncounted as uncounted_fallback,
};
pub(crate) use pocket::plan_passes;
pub use pocket::{
    PocketParams, PocketStrategy, pocket, pocket_entered, pocket_entered_with_relief,
    pocket_started, pocket_started_on, pocket_started_picked_on,
};
pub use pocket_avoid::{
    pocket_avoid, pocket_avoid_entered_started, pocket_avoid_entered_started_on,
    pocket_avoid_entered_with_relief, pocket_avoid_started, pocket_avoid_started_on,
    pocket_avoid_with_relief,
};
pub use pocket_hsm_start::trochoidal_pass_start_refusal;
pub use pocket_plan::pocket_tool_fits;
pub use pocket_v2::{V2_FINISH_ALLOWANCE, V2_POCKET, pocket_v2, pocket_v2_settings};
pub use pocket_zigzag::boundary_rings_probe;
pub(crate) use pocket_zigzag::{SeamWrap, ringed_passes as zigzag_ringed_passes};
pub use predrilled::PreHole;
pub(crate) use predrilled::reseat as reseat_on_hole;
pub use rest_prior::{
    PRIOR_Z_TOL, rest_plan_stock, rest_pocket_previous, rest_pocket_previous_avoid_with_relief,
    rest_pocket_previous_with_relief, rest_stock_from_columns,
};
pub use rest_prior_adaptive::{
    REST_ADAPTIVE_ENTERED, REST_ADAPTIVE_NO_STOCK, rest_adaptive_previous,
};
pub use rest2d::{
    REST_FILM, REST_MARGIN, REST_NEEDS_STOCK, REST_REACH, RestParams, RestPlan, RestSource,
    rest_plan, rest_pocket, rest_pocket_avoid_with_relief, rest_pocket_with_relief, rest_strategy,
};
pub use ring::{on_boundary, ring_is_circular};
pub use sketch_trace::TraceStrokes;
pub use slot_along::slot_along;
pub use slot_band::slot_centre_band;
pub use slot_ends::extended_ends as slot_extended_ends;
pub use slot_path::{
    CenterPath, CenterPiece, JOIN_TOL as SLOT_PATH_JOIN_TOL, PATH_SAG as SLOT_PATH_SAG,
};
pub use slot_picks::picked_ends as slot_picked_ends;
pub use slot_picks::trochoidal_slot_starts_at_a;
pub use slot_predrilled::slot;
pub use slot_room::{FIT_TOL as SLOT_FIT_TOL, SlotBound, SlotFit};
pub use slot_round::{FLOOR_TOL as SLOT_FLOOR_TOL, round_floor_refusal, slot_round};
pub use slots::{SlotParams, TraceParams, chord_clears, slot_drilled, trace};
pub use tab_bridge::TABS_HELD_NOTE;
pub use tab_leads::{TAB_LEAD_BESIDE, TAB_LEAD_IN, TAB_LEAD_OUT};
pub use tab_lift::{TAB_LIFT_LEFT, TabLift};
pub use thread_exit_law::{thread_bottom_exit_note, thread_exit_note, thread_exit_run};
pub use thread_lead_law::boss_lead_refusal;
pub use thread_mill::{
    EXTERNAL_THREAD_DEPTH_PER_PITCH, MAX_SPRING_PASSES, MAX_THREAD_STARTS, PassSchedule,
    THREAD_DEPTH_PER_PITCH, ThreadForm, ThreadHole, ThreadParams, ThreadPasses, thread_mill,
};
pub use thread_step::resolve_thread_steps;
pub use trace_avoid::trace_avoid;
pub use trace_picks::trace_picked;
pub use trochoid_air::lifted_cut;
pub use trochoid_slot::{
    DEFAULT_MAX_ENGAGEMENT, DEFAULT_MICROLIFT, TrochoidParams, TrochoidPlan, TrochoidReturn,
    plan_trochoidal_slot, trochoidal_slot,
};
pub use trochoid_v2::{V2_TROCHOIDAL_SLOT, trochoid_v2, trochoid_v2_settings};
pub use undercut::{
    MAX_BULGE as UNDERCUT_MAX_BULGE, UndercutParams, undercut, undercut_band, undercut_in_material,
    undercut_station,
};
pub use undercut_reach::undercut_step_limit;
pub use unreached::{unreached_corner_note, unreached_corners, unreached_note, unreached_pieces};
pub use vcarve::{RECESS_NOTE, VCarveParams, goes_round_recess, has_recess, v_carve};
pub use vcarve_faces::{CarveCone, cut_beside, cut_into};
pub use vcarve_source::carving_shape;
pub use {contour_start_reach::pick_reach, contour_stock_start::StockSolid};
pub use {
    face_stage::face_v2::{Band, FaceV2Job, Obstacle, V2_FACE, face_v2, face_v2_envelope},
    offset_v2::{V2_OFFSET, offset_v2, offset_v2_settings},
};
// The HSM planner's door, its arc proofs and its microlift link, read
// by the 3-D ladder's per-level port (`machining3d::hsm`, M11.4).
pub(crate) use adaptive::Return;
pub(crate) use arc_cross::{crossing_free, moves_cross_prior, seg_crosses_prior};
pub(crate) use arc_proof::{ProofTally, fit_proved};
pub(crate) use arcs::push_segs;
pub(crate) use microlift::{PlungeLaw, link_at as microlift_link};
pub use pocket_hsm::{RINGS_FALLBACK, rings_fallbacks};
pub(crate) use pocket_hsm::{adaptive_passes_with_feeds, choose_entry, in_air};
pub(crate) use waterscan::chord_crosses_path;
