//! Dexel (Z-map) stock simulation for 3-D roughing (M2.1b).
//!
//! Provenance: the dexel/Z-map material model is classic published CAM
//! simulation literature (a column-wise height field of remaining
//! material, subtracted per swept tool disc); the region algebra is our
//! Clipper2 wrapper. Provenance also by omission: this grid is the
//! VERIFICATION layer, never the source of truth - operation geometry
//! and tolerance laws keep evaluating against the mesh itself (the
//! ROADMAP's standing rule for any discretized stock).
//!
//! ## The laws here
//!
//! - **Column model.** Every cell holds one number: the Z of the top of
//!   the material standing at that XY. This is exact for everything
//!   this codebase cuts - a Z-plunge world whose tools never machine
//!   under an overhang - and it is the same discretization that makes
//!   `machining3d::material_above` answerable per plane. Undercuts
//!   would need a voxel octree; they need it nowhere yet.
//! - **Subtraction is conservative.** A move removes, per cell, the
//!   LOWEST Z the tool bottom reaches while its disc touches the cell
//!   center - computed from the exact interval of the move that is in
//!   reach, not from the endpoints. XY arcs sweep the TRUE arc
//!   (`dexel_arc`, #402): inscribed chords stand a sagitta nearer the
//!   arc's centre, which over-cuts toward a convex corner (a gouge the
//!   tool never committed, refusing a correct post) and under-cuts
//!   away from it (a concave wall's real gouge hidden) - no chord
//!   placement is honest on both sides at once. XZ / YZ arcs still
//!   ride their in-plane chords.
//! - **Rapids touch nothing** (RS-274 G0 practice: no material contacts
//!   a tool moving at rapid). Feeds and plunges cut.
//! - **The ball atom is exact, not sampled** (`cut_ball`): a sphere's
//!   bottom above a cell is a convex function of the chord parameter,
//!   so its minimum is at a window end or at one stationary point that
//!   a sign-guarded quadratic finds in closed form. Endpoints alone
//!   would over-report rest (and could hide a gouge); the full law is
//!   cheap and never guesses.
//! - **Part surface is read from the mesh**, facet-plane interpolation
//!   at cell centers over each facet's XY bounding box: the highest
//!   surface covering a cell is that column's part top (`-inf` when no
//!   facet covers it - air everywhere along the column). Rest material
//!   and gouges are both measured against this, so the sim's verdict
//!   uses the model, not a second hand-entered surface.
//! - **The program sim chains ops, never re-plans them** (M2.3): the
//!   same conservative atoms, fed the cached paths in program order,
//!   so the grid answers "what does this whole NC program leave
//!   standing" - the stock-comparison deviation and its color map read
//!   that answer, and the post gate judges it once at the end.
//! - **Deviation is located, not just counted** (M2.3): the program
//!   report carries the XY and the sim's own Z of its worst rest and
//!   worst gouge cells, because "the toolpath is trusted before the
//!   machine sees it" means a human can point at where the program is
//!   trusted to be right, or wrong. Columns that answer no verdict
//!   (air in the stock, or air in the model) carry NaN, never a zero
//!   dressed up as a clean bill of health.
//! - **A gouge is judged with `tol` sideways too** (#299, `wall_slack`):
//!   against the lowest part top within `tol` of the column centre, so
//!   a centre microns inside a finished wall is not charged the wall.
//!   A caller that has the moves judges each clean column whose cell
//!   holds a wall again on a finer lattice (#2846, `wall_refine`), so a
//!   cut past the wall between two centres still convicts.

mod arc_true;
// #6555: the stock at the start of one operation, and the first-level law.
mod at_start;
mod at_start_level;
mod backend;
mod backend_build;
mod backend_edit;
mod carried;
mod carried_boundary_scan;
mod swept_top;
// #7147: one shared work budget for the carried-stock boundary scans.
mod carried_read;
mod carried_scan_work;
mod carry;
mod carry_boundary;
mod carry_boundary_prune;
mod carry_bounds;
mod carry_cut;
mod carry_exact;
mod carry_history;
mod carry_verdict;
mod side_cap;
mod side_reach;
mod side_search;
// #7307: a region reads the history cuts whose XY reach can meet it.
mod cut_reach_index;
// #5435: what a carried body held before a turn bounds what it holds after.
mod carry_memory;
// #9319: a body that meets itself when it is moved is one part.
mod carry_capsule;
pub mod carry_overlap;
mod carry_profile;
mod carry_round_cut;
// #874: the side-on quarter turns.
mod carry_side;
mod carry_side_section;
mod carry_spans;
// #5435: any other rigid turn.
mod carry_tilt;
// #9351: the read of a tilted turn that a law judges.
mod carry_cover;
mod columns;
mod cut;
mod dexel;
mod dexel_arc;
mod dexel_ball;
mod laid_cylinder;
mod laid_outline;
// #541: the sinker electrode's box atom.
mod dexel_box;
mod dexel_bull;
mod dexel_tip;
// #1152: the sinker body electrode's outline atom.
mod declared_gaps;
mod declared_layers;
mod dexel_outline;
// #9331: the declared material that any part of a column touches.
mod deviate;
mod touched_gaps;
// #7192: how far a convicted gouge reaches into the part.
mod corner_relief;
mod edge_break;
mod overcut;
// #7091: a through bore is air on its true circle, not on its chords.
mod true_bore;
// A declared wire thread insert's prep bore (STI): the cut past the drawn wall.
mod insert_bore;
mod wall_anchor;
// #1595: the mark an Engrave or Trace declared.
mod display;
mod dual;
mod mark;
// #2626: the f32 twin of the GPU cell cut and its brick work list.
mod cut_twin;
mod cut_twin_dist;
mod cut_twin_lathe;
mod cut_twin_work;
// #2629 (GPU stock sim S3b): the playback layer of the twin-able ops.
mod field;
mod field_arc;
mod field_batch;
mod field_blade;
mod field_body;
mod field_box;
mod field_brick;
mod field_bull;
mod field_carry;
mod field_carry_cut;
mod field_cut;
mod field_dove;
mod field_floor;
mod field_gen;
mod field_lathe;
mod field_prism;
mod field_ray;
mod field_rotary;
mod layer_play;
// #2268: the eye's rotary slice and the lathe plan, which playback reads.
mod field_shell;
mod field_solid;
mod field_sweep;
mod field_turn;
mod lathe_plan;
mod rotary_slice;
// #1444: the undercut cutter's head and neck solids.
mod field_undercut;
mod gouge;
// #7090: the gouge walk with 3-D box bounds per bin and per facet.
mod gouge_index;
mod hermite;
pub mod iso;
mod kernel;
mod march;
mod march_up;
mod march_verdicts;
mod partial;
pub mod preview;
mod qef;
mod ridge;
mod ridge_index;
mod ridge_scan;
mod scan;
mod scan_arc;
mod scan_hidden;
mod scan_hidden_scope;
mod scan_hidden_solid;
mod scan_hidden_stock;
// #7409: the rotary ball kinds' envelope against the part grown by their allowance.
mod scan_leave;
mod scan_near;
// The reach of an upright ball under the part's own roof.
mod scan_reach;
mod scan_turned;
// #6224: the sure cut, a column grid that bounds each whole cell from above.
mod sure;
mod sure_cover;
pub(crate) use sure_cover::SureCuts; // #9581
mod lay; // #9212
// #9175: the stock that stands beside the own block of a setup.
mod standing_rim;
mod standing_rim_shape;
mod taper_tip;
mod tiles;
// #9432: the height at the touch of a probe, on a grid that is too coarse for it.
mod touch_top;
mod wall_slack;
// #2846: wall cells judged again on a finer lattice with the moves that cut them.
mod wall_refine;

pub use at_start::{ProgramAhead, StockAtStart, first_level_top, region_top};
pub use at_start_level::{LevelTop, STOCK_AT_START_NOTE, Unproven};
pub use backend::{Backend, FIELD_BAND, FIELD_VERDICT_EPS, LATHE_COLUMN_REFUSAL, Stock};
pub use backend_edit::SET_TOPS_FIELD_REFUSAL;
pub use carried::{CarriedStock, FieldBody, clip_columns_under, lattice_of_grid};
pub use carried_boundary_scan::{
    boundary_box_penetration, boundary_box_penetration_within, boundary_mesh_penetration,
    boundary_mesh_penetration_within,
};
pub use carried_scan_work::{SCAN_WORK_BUDGET, ScanWork};
pub use carry::{Body, CARRY_TURN_REFUSAL, LatticeTurn};
pub use carry_boundary::RegionStock;
pub use carry_cover::TiltRead;
pub use carry_side::{CarryTurn, FIELD_SIDE_CARRY_REFUSAL, SideTurn};
pub use carry_tilt::{FIELD_TILT_CARRY_REFUSAL, TiltTurn};
pub use columns::Columns;
pub use corner_relief::credit_corner_reliefs;
pub use cut::{POSED_REFUSAL, SimOp, auto_cell, first_posed, simulate};
pub(crate) use cut::{check_ops, subtract_moves};
pub use declared_gaps::DeclaredGaps;
pub use deviate::{
    DEV_TOL, Deviation, OffPart, ProgramSim, SimSurface, color_classes, deviate, off_part,
};
pub use dexel::{Dexel, reach};
pub use dexel_box::{BOX_ARC_REFUSAL, simulate_box};
pub use dexel_outline::{OUTLINE_ARC_REFUSAL, simulate_outline};
pub use edge_break::credit_breaks;
pub use insert_bore::{InsertBore, credit_insert_bores};
pub use laid_outline::LaidBar;
pub use mark::{Mark, credit_marks};
pub use overcut::{Overcut, overcut};
pub use partial::{PartialCut, clamp_frac, partial_move};
pub use standing_rim::{Rim, RimMet, RimPass, RimTool};
pub use standing_rim_shape::OwnBlock;
pub use sure::{cap_finite_top, simulate_sure, sure_box_top, sure_top};
pub use swept_top::{Capsule, SweptTop, swept_top};
pub use taper_tip::{FIELD_TIP_REFUSAL, TaperTip};
pub use true_bore::{BORE_FIT_LIMIT, BORE_SAGITTA_LIMIT, ThroughBore, credit_through_bores};
pub use wall_anchor::{models_a_bevel, on_walls};
pub use wall_refine::{WALL_REFINE_REFUSAL, refine_walls};
// The floor a mark must leave on the part's underside (#1595).
pub use crate::verify::MARK_FLOOR;
pub use cut_twin::{
    KIND_LATHE, LATHE_HULL_MAX, TWIN_TILT_ULPS, TWIN_ULPS, TileChord, TwinChord, TwinTool, UP32,
    cell_cut, from_ordered_bits, ordered_bits,
};
pub use cut_twin_work::{
    ARC_TWIN_SAG_CELLS, TWIN_MAX_CELLS_PER_CHORD, TwinItem, TwinWork, WorkItem, run_twin,
    run_twin_items_onto, twin_cut, twin_items, twin_refusal, twin_work,
};
pub use field::SdfField;
pub use field_batch::CutStats;
pub use field_blade::{CROWN_SAG_TOL, LatheProfile};
pub use field_body::Lattice;
pub use field_carry::{CarriedField, Clip, ClipRefusal, box_signed};
pub use field_cut::SdfTool;
pub use field_floor::{ColumnSpan, FloorRead};
pub use field_lathe::{LatheAxis, MERIDIAN_TOL};
pub use field_rotary::{
    ChordLaw, MAX_SUBCHORDS, ROTARY_COLUMN_REFUSAL, RotaryChordStats, rotary_chords,
    rotary_chords_law,
};
pub use field_undercut::undercut_layer_pieces;
pub(crate) use gouge::dist_pt_tri;
pub use gouge::dist_seg_tri;
pub use kernel::{StockError, StockReport, cells_across, measure, part_surface};
pub use lathe_plan::LathePlan;
pub use layer_play::{
    LAYER_KEY_BUDGET, LAYER_KEYS, LayerCutter, LayerKey, LayerPlay, LayerSpan, cpu_layer_cutter,
    lathe_layer_tool, layer_tool, merge_max,
};
pub use preview::{Preview, PreviewCamera, preview};
pub use rotary_slice::{rotary_pose_tol, simulate_rotary_slice};
pub use scan::{
    EnvelopeReport, envelope_scan, envelope_scan_centers, envelope_scan_turned,
    envelope_scan_with_stock, envelope_scan_with_stock_scope, envelope_scan_within,
};
pub use scan_hidden::{HiddenRest, ScanBudget};
pub use scan_leave::{envelope_scan_leave, envelope_scan_leave_scope};
pub use scan_reach::{envelope_scan_upright, envelope_scan_upright_scope};
