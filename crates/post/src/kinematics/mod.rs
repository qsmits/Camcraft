// Provenance: clean-room implementation from public 5-axis XYZAC trunnion geometry and Rodrigues rotation math.

//! Pure-Rust inverse kinematics: the table-table XYZAC solver, and `RotaryChain` (#4597) for
//! table/table, head/table and head/head machines.
//!
//! Shared between machine reachability validation and post processors so
//! simulated and posted `X/Y/Z/A/C` coordinates agree identically.

mod chain;
mod chain_solve;
mod emit;
mod math;
mod orient;
mod path;
mod position;
mod segment;
mod solve;
#[cfg(test)]
mod tests;
mod travel;
pub mod turning_chain;
mod turning_chain_geom;
mod types;

pub use crate::post::g93::{
    AxisSpeedLimits, G93Decision, G93Error, G93Options, G93Timing, solve_g93_solved_moves,
};
pub use chain::{ChainRotary, ChainSpec, LayoutClass, RotaryChain, RotarySpec, Side, sign_factor};
pub use chain_solve::{ChainPose, ChainSolver};
pub use math::{forward_machine, forward_part, validate_trunnion};
pub use orient::{OrientCandidate, orient_candidates, subproblem1, subproblem2, tool_axis_in_part};
pub use path::{solve_path, solve_path_from, solve_path_platter, solve_path_wound, solve_toolpath};
pub use position::{head_tip_offset, machine_xyz, part_point, table_point, tip_from_xyz};
pub use segment::{MoveInput, MoveLimits, MoveSolution};
pub use solve::{AcSolver, analytical_branches};
pub use types::{
    AcCandidate, AcTrunnionConfig, KinematicsError, MachinePose, PartPose, PathMove, PathOptions,
    RotaryAxisConfig, RotarySignConvention, SectionBoundary, SolvedMove, ValidatedTrunnion,
};
