//! The plate that earlier wire cuts leave (#8360): each cut's kerf, and for a
//! closed cut every piece that it frees, is taken out of a stock section.
//! Provenance: polygon booleans of `geo2d` over the wire laws' own reading of a
//! path (`kerf`, `passes`); our own code.

use super::slug::{components, kerf_at, plate_at};
use super::{kerf, passes, passes_tabbed, CutSide, TabbedCut, SLUG_AREA_TOL};
use crate::cl::Toolpath;
use crate::geo2d::{Loop, Point2, Region};

/// One earlier wire cut whose kerf and enclosed slugs are already gone
/// from the plate at heights `z` within `z_span` (#8360).
pub struct PriorCut<'a> {
    pub name: &'a str,
    pub path: &'a Toolpath,
    pub kerf_offset: f64,
    pub skim_offsets: &'a [f64],
    pub side: CutSide,
    /// A tabbed cut: its passes' move ranges, as [`super::WireJob::tabbed`].
    pub tabbed: Option<&'a TabbedCut>,
    pub taper: bool,
    pub z_span: (f64, f64),
}

fn kerf_hull(kerf: &Region) -> Result<Region, String> {
    let pts: Vec<Point2> = kerf.loops().iter().flat_map(|l| l.points().iter().copied()).collect();
    let hull = Loop::convex_hull(&pts).map_err(|e| e.to_string())?.ok_or_else(|| "the kerf encloses no area".to_owned())?;
    Region::new(vec![hull]).map_err(|e| e.to_string())
}

/// Remove the material cut away by an earlier wire operation `prior`
/// from `stock` at height `z` (#8360): its swept kerf across all
/// passes, and for a closed cut every enclosed piece (and any loose
/// scrap left wholly inside the kerf's convex hull). Returns `stock`
/// unchanged when `z` lies outside `prior.z_span`.
///
/// # Errors
/// An earlier cut whose path, passes, or remaining plate cannot be
/// read, or when `closed_follower` is true and an earlier cut splits a
/// plate piece into more than one separate piece (nothing states which
/// piece remains clamped).
pub fn cut_stock(
    stock: &Region,
    z: f64,
    prior: &PriorCut<'_>,
    closed_follower: bool,
) -> Result<Region, String> {
    if stock.is_empty() || z < prior.z_span.0 - 1e-6 || z > prior.z_span.1 + 1e-6 {
        return Ok(stock.clone());
    }
    if !(prior.kerf_offset.is_finite() && prior.kerf_offset > 0.0) {
        return Err(format!("earlier wire cut '{}' has kerf offset {} (not a positive number)", prior.name, prior.kerf_offset));
    }
    let wire = kerf::polyline(prior.path, prior.taper).map_err(|why| format!("earlier wire cut '{}' cannot be read: {why}", prior.name))?;
    let open = matches!(prior.side, CutSide::Open | CutSide::Centre);
    let passes = match (open, prior.tabbed) {
        (true, _) => passes::split_open(&wire, prior.kerf_offset, prior.skim_offsets),
        (false, Some(t)) => passes_tabbed::split(prior.path.moves.len(), prior.kerf_offset, prior.skim_offsets, t, prior.side),
        (false, None) => passes::split(&wire.pts, prior.kerf_offset, prior.skim_offsets),
    }
    .map_err(|why| format!("earlier wire cut '{}' cannot be read: {why}", prior.name))?;
    let (kerf, _) = kerf_at(&wire, &passes, z).map_err(|why| format!("earlier wire cut '{}' cannot be read: {why}", prior.name))?;
    let hull = if open {
        None
    } else {
        Some(kerf_hull(&kerf).map_err(|why| format!("earlier wire cut '{}' cannot be read: {why}", prior.name))?)
    };
    let mut remaining = Vec::new();
    for piece in components(stock)? {
        if piece.area() <= SLUG_AREA_TOL {
            continue;
        }
        let after = match &hull {
            None => piece.difference(&kerf).map_err(|e| e.to_string())?,
            Some(h) => plate_at(&piece, &kerf, h)?,
        };
        let subs: Vec<Region> = components(&after)?
            .into_iter()
            .filter(|p| p.area() > SLUG_AREA_TOL)
            .collect();
        if subs.len() > 1 && closed_follower {
            return Err(format!(
                "the wire laws cannot judge the remaining stock: earlier {} cut '{}' split the plate into {} separate pieces (none is stated as clamped)",
                prior.side.word(),
                prior.name,
                subs.len()
            ));
        }
        remaining.extend(subs);
    }
    let mut it = remaining.into_iter();
    let Some(mut acc) = it.next() else {
        return Ok(Region::empty());
    };
    for p in it {
        acc = acc.union(&p).map_err(|e| e.to_string())?;
    }
    Ok(acc)
}
