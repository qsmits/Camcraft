//! The Limit boundary of a 2D Contour, at the generator's arms: which
//! arms a Limit can trim (the picked rings and runs of a selection), the
//! refusal by name of the others, and the trim itself, after the area
//! law, through `machining2d::confine_to_limit`.
//!
//! Provenance: machining-region containment of published CAM practice
//! (a toolpath kept to a bounding region); the laws are ours. No vendor
//! material consulted.

use super::*;
use crate::machining2d::{Confined, confine_to_limit};

/// Why the Contour arm about to run cannot honor a Limit boundary, or
/// `None` (no Limit set, or the picked-selection arm, which trims).
pub(super) fn arm_refusal(
    area: Option<&AreaCtx>,
    params: &OpParams,
    src: &SrcRef,
    sketch: bool,
    open: bool,
) -> Option<GenError> {
    if !matches!(params, OpParams::Contour { .. }) || !area.is_some_and(|c| c.controls.has_limit()) {
        return None;
    }
    let why = if open {
        "a Limit boundary trims the rings a 2D Contour rides, and an open boundary makes it ride the open chain instead - remove one of them"
    } else if sketch {
        "a Limit boundary trims picked model rings - a sketch Contour rides its drawn chains; draw them to the extent to cut instead"
    } else if !matches!(src, SrcRef::Selection(_)) {
        "a Limit boundary trims the picked rings of a 2D Contour - pick the outline's edges or faces as the selection instead of the whole model"
    } else {
        return None;
    };
    Some(GenError::Invalid(why.into()))
}

/// A selection of open runs only, with a Limit set: the Limit trims the
/// rings of a closed outline, and the runs are cut as picked.
pub(super) const RUNS_ONLY: &str = "a Limit boundary trims the closed rings a 2D Contour rides, and these picks are open runs only - pick the closed outline, or pick the runs to the extent to cut and remove the Limit";

/// The Limit of `ctx`, read before the area law takes the context.
pub(super) fn limit_of(ctx: Option<&AreaCtx>) -> Result<Option<Region>, GenError> {
    ctx.map_or(Ok(None), AreaCtx::limit)
}

/// The selection arm's rings and runs inside `limit` (unchanged with
/// none): the rings it crosses become open runs that the arm's run pass
/// cuts on their air side.
pub(super) fn confine(region: Region, runs: Vec<Vec<Point2>>, limit: Option<&Region>) -> Result<Confined, GenError> {
    match limit {
        None => Ok(Confined { rings: region, runs, opened: 0, note: None }),
        Some(l) => confine_to_limit(&region, &runs, l),
    }
}
