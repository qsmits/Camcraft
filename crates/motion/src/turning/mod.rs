//! turning - the lathe branch of the generator seam (M5.2 A).
//!
//! The mill crates above spin the TOOL; here the WORK spins and the
//! insert traverses in the XZ half-plane about the axis of revolution.
//! That axis is not re-derived: it is the very line stage E's
//! [`crate::multiaxis::axis::fit`] reads off the facet normals, so
//! "where the spindle is" stays one truth across families, and a
//! model that says nothing of turning refuses here by the same words
//! it refuses with there.
//!
//! The stage-A kernel is Facing: a ladder of Z stations stepped from
//! the facing plane toward the work's top, each station cut by one
//! radial pass of the insert's nose circle THROUGH the axis. Stage B
//! adds the profile kinds: [`profile`]'s silhouette of the bar in
//! (station, radius), [`offset`]'s ride of the nose on it, and
//! [`prof`]'s finish and concentric roughing ladders built from that
//! pair. Stage C adds the blade: [`revolve`]'s meridian verdict of
//! what a banded cut leaves, and [`blade`]'s grooving, groove-
//! finish and parting sweeps built on the same silhouette. Stage D
//! added [`thread`]'s helical ladder (its passes laid by
//! [`infeed`]'s plan since #416); stage E adds [`contour`]'s
//! promised-face rides - chamfer, taper, multi-pass - and stage E2
//! [`form`]'s crown gauges. Stage F adds [`bore`]: the profile
//! ride's inside twin, the nose walking a hole's inner wall. The
//! rest join as their own files; the axis frame below is what they
//! all share.
//!
//! Provenance: lathe facing as a radial-pass ladder at axial
//! stations - standard turning practice from machine-tool handbooks
//! and the RS-274 linear/circular move vocabulary; the silhouette
//! and station mathematics are our own, composed on this codebase's
//! axis-fit law. No vendor strategy or post output was inspected.

pub mod blade;
pub mod blade_law;
pub mod bore;
pub mod contour;
mod crest;
pub mod cut_way;
pub mod face;
pub mod form;
pub mod g76_clearance;
pub mod infeed;
pub mod offset;
pub mod parting;
pub mod parting_law;
pub mod prof;
pub mod profile;
mod radial_picks;
pub use radial_picks::{RadialCut, with_radial_picks};
pub mod revolve;
mod revolve_blade;
pub mod start_exit;
pub mod start_exit_blade;
pub mod stock;
pub mod thread;
mod thread_cycle;
mod thread_dips;
mod thread_form;
pub mod thread_law;
pub mod thread_taper;

pub use blade::{
    GrooveFinishParams, GrooveRoughParams, PartParams, groove_finish, groove_finish_in,
    groove_rough, groove_rough_in, part, part_in,
};
pub use blade_law::{
    BladeLeg, blade_program_warnings, blade_program_warnings_excess, blade_warnings,
    blade_warnings_excess,
};
pub use bore::{BoreParams, bar_spans, bore, bore_way, centred_nose};
pub use contour::{
    ChamferParams, MultiPassParams, TaperParams, chamfer, chamfer_in, chamfer_way, multi_pass,
    multi_pass_in, multi_pass_way, taper, taper_in, taper_way,
};
pub use cut_way::CutWay;
pub use face::{FacingParams, facing};
pub use form::{FormParams, form, form_in, form_warnings, form_warnings_excess};
pub use infeed::{DepthSchedule, InfeedMethod, ThreadInfeed};
pub use offset::profile_offset;
pub use parting_law::{
    CHUCK_NOTE, KERF_TOL, PartKept, PartKerf, WasteSide, chuck_side, part_kerf_refusal,
    part_kerf_refusal_for, plane_inside_model, rule_decides,
};
pub use prof::{
    ProfileFinishParams, ProfileRoughParams, profile_finish, profile_finish_in, profile_finish_way,
    profile_rough, profile_rough_in, profile_rough_way,
};
pub use profile::{Profile, profile_of, silhouette};
pub use revolve::{BandMove, Floor, gouge_tol_on};
pub use start_exit::{PickLaw, with_picks};
pub use start_exit_blade::{BladePickLaw, with_blade_picks};
pub use stock::StockEnv;
pub use thread::{
    ThreadParams, ThreadToolForm, helical_refusal, insert_fits_pitch, insert_pitch_refusal, thread,
    thread_in, thread_planned_in, thread_planned_with_form_in,
};
pub use thread_cycle::{cycle_infeed_band, part_band_clear};
pub use thread_dips::{MIN_DIP_HEIGHT, ThreadDips};
pub use thread_law::{
    thread_hand_warnings, thread_warnings, thread_warnings_excess, thread_warnings_with_form,
    thread_warnings_with_form_excess,
};
pub use thread_taper::{MAX_TAPER, PIPE_TAPER};
