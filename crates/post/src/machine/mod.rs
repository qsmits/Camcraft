//! The machine-definition seam: `.mch` grammar as data (`def`) and the
//! file's reader (`parse`) - the same facts `post::machine::mirror`
//! restates for scripts. Pure serde; no world, no units glue (that is
//! the app's `machine` module, which re-exports all of this).
//! [`MachineCheck`] judges program values without a document or ECS world.

pub mod def;
mod default_coolant;
mod direction;
pub mod edm;
pub mod edm_codes;
mod edm_conditions;
pub mod edm_dielectric;
mod edm_named;
pub mod edm_taper;
pub mod envelope;
mod operator_side;
pub use operator_side::OperatorSide;
mod kind;
pub mod marking_head;
pub use marking_head::MarkingHead;
pub(crate) mod installation;
pub use installation::{
    ChangeCall, ControllerIdentity, DNumberRule, GCodeSystem, GrblControl, HaasControl,
    ManualChangeVerified, SinumerikLanguage, ToolChangeMode,
};
mod no_spindle;
mod parse;
mod parse_parts;
mod plasma;
mod post_name;
mod waterjet;
pub use waterjet::waterjet_refusals;
mod laser;
pub use laser::laser_refusals;
mod limits;
mod readout;
mod rows;
mod stated_travel;
mod swing;
pub mod tilt_chain;
pub use swing::{WORK_LENGTHS, turns_work, work_length_refusals};
pub mod reservations;
mod tooling;
mod tree;
mod trunnion;
mod urdf;
mod urdf_keys;

pub use def::*;
pub use default_coolant::default_coolant_refusal;
pub use direction::{
    AxisDirection, inverted_axis_line, inverted_motion, inverted_phrase, untranslated_inversion,
};
pub use edm::{Edm, ORBIT_KINDS, OrbitWord, SINKER_KEYS, WIRE_KEYS, edm_refusals};
pub use edm_codes::SINKER_CODES;
pub use edm_conditions::{
    CONDITION_KEYS, CONDITION_ROLES, Condition, ConditionField, MAX_WIRE_MM, WIRE_MATCH_MM,
    condition_refusal, id_key as condition_id_key, wear_rate_ok,
};
pub use edm_dielectric::{FLUSHING_WORDS, Flushing, TANK_WORDS, Tank};
pub use edm_taper::{AngleSide, TaperAngle, TaperCorner};
pub use parse::{parse_mch, parse_mch_with};
pub use plasma::plasma_refusals;
pub use post_name::{parse_post_name, post_name_refusal};
pub use tooling::{HolderInfo, HolderLookup, SPINDLE_MOUNTS, mount_check, tooling_refusals};
pub use tree::{
    MachineTree, MovingSide, PartKind, SpindleBody, ToolStation, TreePart, parse_mch_tree,
};
pub use trunnion::{RotarySignConvention, trunnion_refusals};
pub use urdf::{UrdfJointMap, UrdfRootFrame, UrdfSpec, urdf_refusals, urdf_text_refusals};

mod check;
mod feed_share;
mod judge;
mod span;
pub use check::{MachineCheck, REPORT_CAP, SPINDLE_FIX, SourceLocation, spindle_range_warning};
pub use span::Extent;
// Shared with the app-specific plasma, waterjet, EDM and posted-lathe checks.
pub use judge::{fine_bore_gate, move_extremes, say, slowest_axis, tap_gate};
// #6981: each axis against its own share of a move's feed.
pub use feed_share::{MoveFeedCeiling, axis_shares, feed_problem, feed_problem_in, path_posed};
