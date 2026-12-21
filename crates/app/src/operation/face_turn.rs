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
