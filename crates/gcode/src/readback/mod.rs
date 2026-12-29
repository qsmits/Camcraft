//! Read-back of a posted program: the expected plan of the CL path, and the rules that hold the program to it.
//! Provenance: clean-room, from RS-274/NGC (NISTIR 6556), ISO 6983 and HEIDENHAIN Klartext (iTNC 530 user's manual 533 190-22) program semantics and machine-tool handbook practice for clearance planes and rapid traverse; CamCraft's own CL contract (crates/cl).

mod check;
mod compared;
mod coverage;
mod flatten;
mod known;
mod matcher;
mod matcher_holes;
mod plan;
mod rapid_path;
mod report;
mod rules_motion;
mod rules_tolerance;
mod rules_travel;
mod space;
mod trace;
mod trace_klartext;

pub use check::{
    Cancelled, CheckInput, Limits, OpContext, READBACK_TRAVERSE_END_Z, StockBox, check,
};
pub use compared::{Compared, PlanValue, Quantity};
pub use flatten::{
    CHORD_TOL_MM, MATCH_TOL_MM_INCH, MATCH_TOL_MM_METRIC, Unit, WINDOW, Z_EPS, match_tol, unit_word,
};
pub use plan::{
    Envelope, ExpectedPlan, OpFacts, OpPlan, PlanCycle, PlanError, PlanFrame, PlanKind, PlanMove,
    plan_op,
};
pub use report::{Check, Finding, REPORT_CAP, Report, RuleId, Status};
pub use rules_travel::{HALF_STEP_MM_INCH, HALF_STEP_MM_METRIC, half_step};
pub use trace::machine_frame_words;
