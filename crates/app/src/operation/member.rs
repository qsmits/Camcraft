//! A member of a pattern folder is made two times (#9212): as an operation in no folder, and with the copies of its folder.
//!
//! A refusal of the first one is the answer: a folder ends no refusal (`rest::alone`). The second one is the path that is posted. Where
//! the two paths are the same, a finding of each of them holds the post. Where they are not, the copies have more stock, and the path is
//! planned over that stock; it is judged by the same laws as each path, against that higher stock.
//!
//! Provenance: our own design notes.

use flecs_ecs::prelude::World;

use super::generate::run_one;
use super::{GenJob, collect_job};
use crate::cl::Toolpath;
use crate::machining2d::GenError;
use crate::schema::Operation;
use crate::verify::Warning;

/// [`collect_job`] for a path that is made: with the job of the operation in no folder, where its inputs are not the same data.
///
/// # Errors
/// The first refusal of the two.
pub fn collect(world: &World, op: &Operation, op_name: &str) -> Result<GenJob, GenError> {
    let alone = if crate::rest::same_as_alone(world, op_name, op.setup.as_deref()) {
        None
    } else {
        Some(Box::new(crate::rest::as_alone(|| collect_job(world, op, op_name))?))
    };
    Ok(GenJob { alone, ..collect_job(world, op, op_name)? })
}

/// Run a job of [`collect`]. It names no `World`, so it can run on a worker thread.
///
/// # Errors
/// The refusal of the operation in no folder, then the one with the copies.
pub fn run_job(mut job: GenJob) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let Some(alone) = job.alone.take() else { return run_one(job) };
    let (first, found) = run_one(*alone)?;
    let (path, mut warns) = run_one(job)?;
    if path.moves == first.moves {
        let more: Vec<Warning> = found.into_iter().filter(|w| !warns.contains(w)).collect();
        warns.extend(more);
    }
    Ok((path, warns))
}
