//! The plate law of the slug scan (#8347): material holds only while it
//! is joined to the clamped plate - the piece of the stock that keeps
//! the most of the stock's outline once every kerf is burned - by more
//! than the least link, the cutting wire's diameter ([`link_min`]). A piece that the kerf and the
//! plate edge cut off together drops, even where the cut's own outline
//! stays open (a tab gap): a tab that joins a punch only to a sliver at
//! the plate edge holds nothing.
//! Provenance: polygon booleans and offsets of `geo2d` (clipper2): a
//! morphological opening by half the link (a neck thinner than the link
//! parts), over the public reading of a wire cut (the clamps hold the
//! plate at its outside; what the cut parts from it drops). Our own
//! code.

use super::SLUG_AREA_TOL;
use super::{CutSide, TabbedCut};
use crate::cl::Toolpath;
use crate::geo2d::{Point2, Region};

/// The least link (mm) of steel that holds a piece (#8347, the owner's
/// decision): the diameter of the operation's cutting wire. A neck of
/// steel no wider is read as parted - at a plate edge, a pocket mouth,
/// a neighbour contour or the tab itself alike. One law, one place.
///
/// # Errors
/// The wire's diameter is not stated or not a positive number: the
/// least link is not known, so the hold is not judged.
pub fn link_min(wire_diameter: Option<f64>) -> Result<f64, String> {
    match wire_diameter {
        Some(d) if d.is_finite() && d > 0.0 => Ok(d),
        Some(d) => Err(format!("the cutting wire's diameter {d} is not a positive number - the least steel that holds a piece is not known")),
        None => Err("the cutting wire's diameter is not stated - the least steel that holds a piece is not known".into()),
    }
}

/// A link of steel too thin to hold (#8347): the width left and the
/// least that holds (the cutting wire's diameter), mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub left: f64,
    pub need: f64,
}

/// The pieces the plate law parts (`loose`): each piece with its core
/// (the piece opened by half the link), and the plate's core.
pub(super) struct Loose {
    pub(super) pieces: Vec<(Region, Region)>,
    pub(super) plate: Option<Region>,
}

/// How deep into the stock (mm) the outline band reaches when the
/// pieces are weighed for the plate: wider than half the link, so a
/// piece on the outline keeps a footprint in it after the opening.
const BAND: f64 = 1.0;

/// The pieces of `rest` (the material less every kerf) that are not
/// joined to the clamped plate of `stock` by more than `link`,
/// each as its own region. The plate is what stays outside `cut` (the
/// whole cut's filled outline): a piece that keeps the outline only
/// inside it - the punch in a stock no larger than the kerf - is no
/// plate. `None` when the stock's section is empty at this height: the
/// plate edge is not judged there.
pub(super) fn loose(rest: &Region, stock: &Region, cut: &Region, link: f64) -> Result<Option<Loose>, String> {
    let e = |e: crate::geo2d::GeoError| e.to_string();
    if stock.area() <= SLUG_AREA_TOL {
        return Ok(None);
    }
    let half = link * 0.5;
    let band = stock.difference(&stock.offset(-BAND).map_err(e)?).map_err(e)?.difference(cut).map_err(e)?;
    let parts = super::slug::components(&rest.offset(-half).map_err(e)?)?;
    // The plate (#8347 C): looked for in the steel outside the whole cut
    // only - the piece there that keeps the most of the outline, opened
    // by half the link, so a frame thinner than the wire holds nothing.
    // None touches it - nothing is clamped, every piece drops.
    let mut core: Option<(Region, f64)> = None;
    for c in super::slug::components(&rest.difference(cut).map_err(e)?.offset(-half).map_err(e)?)? {
        let touch = c.intersect(&band).map_err(e)?.area();
        if touch > SLUG_AREA_TOL && core.as_ref().is_none_or(|(_, t)| touch > *t) {
            core = Some((c, touch));
        }
    }
    // Then the piece of the opened rest that holds it is the plate.
    let mut plate = None;
    if let Some((k, _)) = &core {
        for (i, c) in parts.iter().enumerate() {
            if c.intersect(k).map_err(e)?.area() > 0.0 {
                plate = Some(i);
                break;
            }
        }
    }
    let mut out = Loose { pieces: Vec::new(), plate: None };
    for (i, c) in parts.into_iter().enumerate() {
        if Some(i) == plate {
            out.plate = Some(c);
            continue;
        }
        // Back to the piece's own size (the opening), within the rest.
        let piece = c.offset(half).map_err(e)?.intersect(rest).map_err(e)?;
        if piece.area() > SLUG_AREA_TOL {
            out.pieces.push((piece, c));
        }
    }
    Ok(Some(out))
}

/// The steel left between a loose piece and the plate (#8347): `None`
/// when the kerf parts them outright; else the widest neck that still
/// joins the two cores (`core`, `plate`: each opened by half the least
/// link `link`), found by halving the opening radius - the width of the
/// thinnest steel on the way, to about a millionth of the link.
pub(super) fn link_of(rest: &Region, core: &Region, plate: &Region, link: f64) -> Result<Option<Link>, String> {
    let e = |e: crate::geo2d::GeoError| e.to_string();
    let joined = |r: f64| -> Result<bool, String> {
        let opened = if r > 0.0 { rest.offset(-r).map_err(e)? } else { rest.clone() };
        for c in super::slug::components(&opened)? {
            if c.intersect(core).map_err(e)?.area() > 0.0 {
                return Ok(c.intersect(plate).map_err(e)?.area() > 0.0);
            }
        }
        Ok(false)
    };
    if !joined(0.0)? {
        return Ok(None);
    }
    let (mut lo, mut hi) = (0.0, link * 0.5);
    for _ in 0..20 {
        let mid = (lo + hi) * 0.5;
        if joined(mid)? {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(Some(Link { left: lo + hi, need: link }))
}

/// What an earlier vertical wire cut of the same plate takes out of it
/// (#8347): each pass swept by its own kerf offset (`k` the rough's,
/// `skims` each later pass's, read as the laws read them: an open run's
/// at its travel moves, a tabbed cut's by its ranges), never across a
/// rapid (the wire is cut there and burns nothing), with all the kerf
/// encloses (the piece it freed has left the plate). A posed (tapered)
/// path is refused by name: read it as not judged.
///
/// # Errors
/// A kerf offset that is not a positive number, or a path or a pass
/// split the wire laws cannot read.
pub fn taken(path: &Toolpath, k: f64, skims: &[f64], side: CutSide, tabbed: Option<&TabbedCut>) -> Result<Region, String> {
    if !(k.is_finite() && k > 0.0) {
        return Err(format!("the kerf offset {k} is not a positive number"));
    }
    let wire = super::kerf::polyline(path, false)?;
    let passes = match (side, tabbed) {
        (CutSide::Open | CutSide::Centre, _) => super::passes::split_open(&wire, k, skims)?,
        (_, Some(t)) => super::passes_tabbed::split(path.moves.len(), k, skims, t, side)?,
        (_, None) => super::passes::split(&wire.pts, k, skims)?,
    };
    let e = |e: crate::geo2d::GeoError| e.to_string();
    let mut swept: Option<Region> = None;
    for p in &passes {
        let Some(run) = p.of(&wire.pts) else { continue };
        // A rapid inside a pass's range (the segment that reaches a break
        // vertex) carries no wire: the run is cut there.
        let mut pieces: Vec<Vec<Point2>> = vec![Vec::new()];
        for (j, q) in run.iter().enumerate() {
            if j > 0 && wire.breaks.contains(&(p.first + j))
                && let Some(last) = pieces.last_mut()
                && !last.is_empty()
            {
                pieces.push(Vec::new());
            }
            if let Some(last) = pieces.last_mut() {
                last.push(*q);
            }
        }
        for piece in pieces.into_iter().filter(|r| r.len() > 1) {
            let r = Region::sweep(&[piece], p.k).map_err(e)?;
            swept = Some(match swept {
                None => r,
                Some(acc) => acc.union(&r).map_err(e)?,
            });
        }
    }
    let swept = swept.ok_or_else(|| "the path has no pass".to_owned())?;
    Region::new(swept.loops().iter().filter(|l| l.area() > 0.0).cloned().collect()).map_err(e)
}

/// Where the plate edge parts a loose piece (#8347): the stock outline's
/// sides the piece stands on, for the finding's words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlateEdge {
    /// A side along Y at this X.
    X(f64),
    /// A side along X at this Y.
    Y(f64),
    /// Both: the plate corner at X, Y.
    Corner(f64, f64),
    /// A slanted side, or more than one side along the same axis.
    Edge,
}

impl PlateEdge {
    /// The edge in words, after "runs off the plate".
    #[must_use]
    pub fn said(self) -> String {
        match self {
            PlateEdge::X(x) => format!("at X{x:.3}"),
            PlateEdge::Y(y) => format!("at Y{y:.3}"),
            PlateEdge::Corner(x, y) => format!("at the plate corner X{x:.3} Y{y:.3}"),
            PlateEdge::Edge => "at its edge".into(),
        }
    }
}

/// How near (mm) a piece's corner must stand to a side of the stock
/// outline to stand on it: the opening gives the straight sides back to
/// the lattice; its round joins stay within the arc tolerance.
pub(super) const ON: f64 = 2e-3;

/// The stock outline's sides that `piece` stands on; `None` when it
/// stands on none (the plate edge is not why it is loose).
pub(super) fn edge_of(piece: &Region, stock: &Region) -> Option<PlateEdge> {
    let (mut xs, mut ys, mut slant): (Vec<f64>, Vec<f64>, bool) = (Vec::new(), Vec::new(), false);
    let corners: Vec<Point2> = piece.loops().iter().flat_map(|l| l.points().iter().copied()).collect();
    for l in stock.loops() {
        let pts = l.points();
        for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            if !corners.iter().any(|&c| super::dist::seg_seg(c, c, *a, *b).0 <= ON) {
                continue;
            }
            let add = |v: &mut Vec<f64>, x: f64| {
                if !v.iter().any(|w| (w - x).abs() < 1e-6) {
                    v.push(x);
                }
            };
            if (b.y - a.y).abs() < 1e-9 {
                add(&mut ys, a.y);
            } else if (b.x - a.x).abs() < 1e-9 {
                add(&mut xs, a.x);
            } else {
                slant = true;
            }
        }
    }
    match (xs.as_slice(), ys.as_slice(), slant) {
        ([], [], false) => None,
        ([x], [], false) => Some(PlateEdge::X(*x)),
        ([], [y], false) => Some(PlateEdge::Y(*y)),
        ([x], [y], false) => Some(PlateEdge::Corner(*x, *y)),
        _ => Some(PlateEdge::Edge),
    }
}

#[cfg(test)]
#[path = "plate_tests.rs"]
mod tests;
