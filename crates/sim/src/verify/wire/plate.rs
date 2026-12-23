//! The plate law of the slug scan (#8347): material holds only while it
//! is joined to the clamped plate - the piece of the stock that keeps
//! the most of the stock's outline once every kerf is burned - by more
//! than the smallest link [`LINK_MIN`]. A piece that the kerf and the
//! plate edge cut off together drops, even where the cut's own outline
//! stays open (a tab gap): a tab that joins a punch only to a sliver at
//! the plate edge holds nothing.
//! Provenance: polygon booleans and offsets of `geo2d` (clipper2): a
//! morphological opening by half the link (a neck thinner than the link
//! parts), over the public reading of a wire cut (the clamps hold the
//! plate at its outside; what the cut parts from it drops). Our own
//! code.

use super::SLUG_AREA_TOL;
use crate::geo2d::Region;

/// The thinnest link (mm) that still joins a piece to the plate: a neck
/// of steel no wider than this is read as parted. Owner question
/// (#8347 decision file): the value is provisional.
pub const LINK_MIN: f64 = 0.04;

/// How deep into the stock (mm) the outline band reaches when the
/// pieces are weighed for the plate: wider than half the link, so a
/// piece on the outline keeps a footprint in it after the opening.
const BAND: f64 = 1.0;

/// The pieces of `rest` (the material less every kerf) that are not
/// joined to the clamped plate of `stock` by more than [`LINK_MIN`],
/// each as its own region. `None` when the stock's section is empty
/// at this height: the plate edge is not judged there.
pub(super) fn loose(rest: &Region, stock: &Region) -> Result<Option<Vec<Region>>, String> {
    let e = |e: crate::geo2d::GeoError| e.to_string();
    if stock.area() <= SLUG_AREA_TOL {
        return Ok(None);
    }
    let half = LINK_MIN * 0.5;
    let band = stock.difference(&stock.offset(-BAND).map_err(e)?).map_err(e)?;
    let mut parts = Vec::new();
    for c in super::slug::components(&rest.offset(-half).map_err(e)?)? {
        let touch = c.intersect(&band).map_err(e)?.area();
        parts.push((c, touch));
    }
    // The plate: the piece that keeps the most of the outline. None
    // touches it - nothing is clamped, every piece drops.
    let plate = parts
        .iter()
        .enumerate()
        .filter(|(_, (_, t))| *t > SLUG_AREA_TOL)
        .max_by(|a, b| a.1 .1.total_cmp(&b.1 .1))
        .map(|(i, _)| i);
    let mut out = Vec::new();
    for (i, (c, _)) in parts.into_iter().enumerate() {
        if Some(i) == plate {
            continue;
        }
        // Back to the piece's own size (the opening), within the rest.
        let piece = c.offset(half).map_err(e)?.intersect(rest).map_err(e)?;
        if piece.area() > SLUG_AREA_TOL {
            out.push(piece);
        }
    }
    Ok(Some(out))
}

#[cfg(test)]
#[path = "plate_tests.rs"]
mod tests;
