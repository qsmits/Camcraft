//! Which way a Face's rows run (#7910, F4), as the turn of the frame the
//! facer lays its rows in: `boundary_turn` turns the region, the facer runs
//! its rows along the laid X, and the path turns back. An area control that
//! lays the rows along an open chain keeps its own turn.
//!
//! Provenance: our own; the shop rule that a face mill runs along the long
//! side in as few rows as it can. No vendor material consulted.

use crate::geo2d::Region;
use crate::machining2d::FaceRows;

/// The turn that lays a Face's rows the way `rows` asks over `region`, with
/// a `d` mm cutter at `stepover`: `turn` itself when an area control set
/// one, else nothing for rows along X and a quarter turn clockwise for rows
/// along Y (the laid X is the world Y; a turn keeps the climb sense).
pub(in crate::operation) fn rows_turn(region: &Region, rows: FaceRows, turn: f64, d: f64, stepover: f64) -> f64 {
    if turn != 0.0 {
        return turn;
    }
    let Some((lo, hi)) = region.bounds() else {
        return 0.0;
    };
    if rows.along_y((hi.x - lo.x, hi.y - lo.y), d, stepover) { -std::f64::consts::FRAC_PI_2 } else { 0.0 }
}

/// The automatic start and exit corners of the Face `op` with a `d` mm
/// cutter, in the part's frame, with the bounds of its region: the corners
/// the generated path starts and ends at, for rows along X and along Y
/// (the reader of the main trial, 23 Dec: the page named the laid frame's
/// corners on a part with rows along Y). `None` for any other kind, or a
/// region that cannot be drawn.
#[must_use]
pub fn face_corners(world: &flecs_ecs::prelude::World, op: &crate::schema::Operation, d: f64) -> Option<((crate::geo2d::Point2, crate::geo2d::Point2), crate::geo2d::Point2, crate::geo2d::Point2)> {
    let super::OpParams::Face { stepover, climb, picks, .. } = &op.params else { return None };
    let rt = super::material_region::region_turn_of(world, op)?;
    let bounds = rt.region.bounds()?;
    let turn = rows_turn(&rt.region, picks.face_rows, rt.turn, d, *stepover);
    let laid = super::turn_region(&rt.region, turn).ok()?;
    let (start, exit) = crate::machining2d::FaceParams::automatic_corners(laid.bounds()?, d, *stepover, [0.0; 2], *climb)?;
    // Back to the part's frame: the inverse of the turn that laid the rows.
    let (s, c) = super::exact_sin_cos(-turn);
    let back = |p: crate::geo2d::Point2| crate::geo2d::Point2::new(c * p.x - s * p.y, s * p.x + c * p.y);
    Some((bounds, back(start), back(exit)))
}
