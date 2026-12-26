//! The live first-traverse read of a member of a pattern folder (#9212). It is read as an operation in no folder first, and each verdict
//! of that read stands. Then it is read with the copies, which can add one: their stock can be another one, and clears none.
//! Provenance: our own design notes.

use flecs_ecs::prelude::World;

use super::super::Operation;
use super::{Merged, live_warnings, merge};
use crate::cl::Toolpath;
use crate::verify::Warning;

/// [`merge`] of the live read, and for a member of a folder of the two reads.
pub(super) fn merged(world: &World, op_name: &str, op: &Operation, path: &Toolpath, cached: &[Warning], script: Option<&str>) -> Merged {
    let read = || merge(live_warnings(world, op_name, op, path, script), cached);
    let mut first = crate::rest::as_alone(read);
    if !crate::rest::same_as_alone(world, op_name, op.setup.as_deref()) {
        let more = read();
        let new: Vec<Warning> = more.warnings.into_iter().filter(|w| !first.warnings.contains(w)).collect();
        first.warnings.extend(new);
        first.held = first.held.or(more.held);
    }
    first
}
