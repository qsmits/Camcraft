//! The slug law (#534, #290 D7): what drops free when the wire's cut
//! closes, by region connectivity. The kerf region (the disc of the
//! kerf offset swept along the wire path) is taken out of the material
//! section; the connected pieces left that lie inside the cut's filled
//! outline are freed, the rest stay held by the stock's outside. A
//! tabbed cut's main cut is read against the clamped plate instead
//! (#8347, `plate_at`): a piece it leaves is held only through steel that
//! reaches past the hull of the whole path's kerf. Where the main cut
//! splits that plate, nothing states which part is clamped: the piece that
//! carries the product must hang on more than half of the plate, or the
//! post is refused (#8347, `HeldByCutOffSteel`). Only the steel the kerf
//! touches is judged plate of the cut: a separate island beside the cut
//! holds nothing and refuses nothing (#8968). Steel that is nowhere one
//! kerf width deep holds nothing either (`HeldByThinSteel`).
//! Provenance: polygon booleans and the disc sweep of `geo2d`
//! (clipper2) over the public reading of a closed wire cut (the
//! enclosed region is cut free: a die's slug, or the punch itself).
//! Our own code.

use super::passes::{self, widest, Pass};
use super::{kerf, CutSide, Wire, WireFinding, WireJob, WireVerdict, SLUG_AREA_TOL};
use crate::cl::Toolpath;
use crate::geo2d::{Loop, Point2, Region};

/// A piece the closed cut frees at one height.
#[derive(Clone, Debug, PartialEq)]
pub struct Slug {
    pub z: f64,
    /// The piece's area, mm².
    pub area: f64,
    /// The middle of the piece's bounds.
    pub at: Point2,
    /// How much of the product the piece holds, mm².
    pub product_area: f64,
}

/// Each outer loop with the holes it carries, as its own region (a hole
/// goes to the smallest outer loop that contains it).
fn components(r: &Region) -> Result<Vec<Region>, String> {
    let (outers, holes): (Vec<&Loop>, Vec<&Loop>) = r.loops().iter().partition(|l| l.area() > 0.0);
    let mut groups: Vec<Vec<Loop>> = outers.iter().map(|o| vec![(*o).clone()]).collect();
    for h in holes {
        let Some(&p) = h.points().first() else { continue };
        let mut best: Option<(usize, f64)> = None;
        for (i, o) in outers.iter().enumerate() {
            let inside = Region::new(vec![(*o).clone()]).map_err(|e| e.to_string())?.contains(p);
            if inside && best.is_none_or(|(_, a)| o.area() < a) {
                best = Some((i, o.area()));
            }
        }
        if let Some((i, _)) = best
            && let Some(g) = groups.get_mut(i)
        {
            g.push(h.clone());
        }
    }
    groups.into_iter().map(|g| Region::new(g).map_err(|e| e.to_string())).collect()
}

fn centre(r: &Region) -> Point2 {
    r.bounds().map_or(Point2::new(0.0, 0.0), |(a, b)| Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5))
}

/// The clamped plate at one height for a tabbed cut's main cut (#8347):
/// the pieces the WHOLE path (main cut and cut-off) leaves that reach past
/// the convex hull of its kerf. A piece the whole cut and the stock's own
/// edge leave wholly inside that hull - a sliver between the kerf and the
/// edge, or a plug in a notch of the outline - is a loose scrap, not plate.
fn plate_at(material: &Region, whole_kerf: &Region, hull: &Region) -> Result<Region, String> {
    let e = |e: crate::geo2d::GeoError| e.to_string();
    let mut plate = Region::empty();
    for piece in components(&material.difference(whole_kerf).map_err(e)?)? {
        if piece.difference(hull).map_err(e)?.area() > SLUG_AREA_TOL {
            plate = plate.union(&piece).map_err(e)?;
        }
    }
    Ok(plate)
}

/// What decides that a piece is held at one height.
enum Hold {
    /// The stock outside the cut's own filled outline holds it.
    Outside(Region),
    /// Only the clamped plate holds it ([`plate_at`]). `taken`: the area
    /// the whole kerf takes out of the material. `firm`: the stock's steel
    /// more than one kerf width from its own outline and from the whole
    /// kerf; `None` when the job states no stock.
    Plate { plate: Region, taken: f64, firm: Option<Region> },
}

/// Why the plate steel a product-carrying piece hangs on does not count.
#[derive(Clone, Copy)]
enum Weak {
    /// The main cut splits the plate, and the piece does not hang on
    /// clearly more than half of it.
    Split,
    /// No part of the steel is one kerf width deep.
    Thin,
}

/// `TOUCH` is the reach a piece grows to be read as standing against the
/// kerf. It is ten units of the grid of `geo2d` (its `SCALE` is 1e6), and
/// far below any real steel width. With one grid unit the rounding of a
/// boolean on a turned edge could remove the overlap, and the split went
/// unseen (#8968). A reach that is too large is on the safe side: it can
/// only refuse an island that stands nearer than the reach to the kerf.
const TOUCH: f64 = 1e-5;

/// A piece stands against the kerf when the piece grown by `TOUCH`
/// overlaps the kerf (#8968): only steel that stands against the kerf is
/// plate of this cut, and a separate piece of material that never stands
/// against it is not part of the comparison.
fn stands_at_kerf(piece: &Region, kerf: &Region) -> Result<bool, String> {
    let e = |e: crate::geo2d::GeoError| e.to_string();
    Ok(piece.offset(TOUCH).map_err(e)?.intersect(kerf).map_err(e)?.area() > 0.0)
}

/// Judge the plate steel `held` that a product-carrying piece hangs on
/// (#8347). The law cannot see the clamps. Only the plate steel the kerf
/// touches is judged (#8968): the piece the main cut splits off stands
/// against the kerf ([`stands_at_kerf`]), and a separate island beside
/// the cut never touches it, so it is not steel of this cut. The steel
/// `held` must be greater than the touched steel apart from it, by more
/// than the kerf itself takes: at less, the side of the lead-in would
/// decide it.
fn weak(held: &Region, plate: &Region, kerf: &Region, taken: f64, firm: Option<&Region>) -> Result<Option<Weak>, String> {
    let e = |e: crate::geo2d::GeoError| e.to_string();
    let mut apart = 0.0;
    for piece in components(&plate.difference(held).map_err(e)?)? {
        if stands_at_kerf(&piece, kerf)? {
            apart += piece.area();
        }
    }
    if apart > SLUG_AREA_TOL && held.area() <= apart + taken {
        return Ok(Some(Weak::Split));
    }
    let Some(firm) = firm else { return Ok(None) };
    let deep = held.intersect(firm).map_err(|e| e.to_string())?.area();
    Ok((deep <= SLUG_AREA_TOL).then_some(Weak::Thin))
}

/// What one height gives: the pieces freed, and the first piece that hangs
/// on steel which does not count.
type Freed = (Vec<Slug>, Option<(Weak, Point2)>);

/// The pieces freed at one height, and the first product-carrying piece
/// that hangs on plate steel which does not count ([`weak`]); or why they
/// cannot be read.
fn freed_at(material: &Region, product: &Region, kerf: &Region, hold: &Hold, z: f64) -> Result<Freed, String> {
    let e = |e: crate::geo2d::GeoError| e.to_string();
    let mut out = Vec::new();
    let mut unanchored = None;
    for piece in components(&material.difference(kerf).map_err(e)?)? {
        let area = piece.area();
        let holding = match hold {
            Hold::Outside(fill) => piece.difference(fill).map_err(e)?,
            Hold::Plate { plate, taken, firm } => {
                let held = piece.intersect(plate).map_err(e)?;
                if unanchored.is_none()
                    && held.area() > SLUG_AREA_TOL
                    && piece.intersect(product).map_err(e)?.area() > SLUG_AREA_TOL
                    && stands_at_kerf(&piece, kerf)?
                {
                    unanchored = weak(&held, plate, kerf, *taken, firm.as_ref())?.map(|why| (why, centre(&piece)));
                }
                held
            }
        };
        if area <= SLUG_AREA_TOL || holding.area() > SLUG_AREA_TOL {
            continue;
        }
        let product_area = piece.intersect(product).map_err(e)?.area();
        out.push(Slug { z, area, at: centre(&piece), product_area });
    }
    Ok((out, unanchored))
}

/// One pass of the slug law over `wire`: the pieces freed at the
/// lowest height holding material, the first height's flag, and the
/// first piece freed at any height.
struct Scan {
    first: Vec<Slug>,
    flag: Option<WireFinding>,
    any: Option<(f64, Point2)>,
    /// Some freed piece, at any height, holds the product.
    any_product: bool,
    /// The first product-carrying piece, at any height, that hangs on
    /// plate steel which does not count (#8347).
    unanchored: Option<(f64, Weak, Point2)>,
}

/// One earlier wire cut whose kerf and enclosed slugs are already gone
/// from the plate at heights `z` within `z_span` (#8360).
pub struct PriorCut<'a> {
    pub name: &'a str,
    pub path: &'a Toolpath,
    pub kerf_offset: f64,
    pub skim_offsets: &'a [f64],
    pub side: CutSide,
    pub taper: bool,
    pub z_span: (f64, f64),
}

/// The kerf at height `z`: each pass swept by its own offset and joined
/// (#536, #538).
fn kerf_of(w: &Wire, passes: &[Pass], z: f64) -> Result<Region, String> {
    let pts = w.at(z);
    let mut kerf: Option<Region> = None;
    for p in passes {
        let Some(run) = p.of(&pts) else { continue };
        let r = Region::sweep(&[run.to_vec()], p.k).map_err(|e| e.to_string())?;
        kerf = Some(match kerf {
            None => r,
            Some(acc) => acc.union(&r).map_err(|e| e.to_string())?,
        });
    }
    kerf.ok_or_else(|| "the path has no pass".to_owned())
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
    let passes = if open {
        passes::split_open(&wire, prior.kerf_offset, prior.skim_offsets)
    } else {
        passes::split(&wire.pts, prior.kerf_offset, prior.skim_offsets)
    }
    .map_err(|why| format!("earlier wire cut '{}' cannot be read: {why}", prior.name))?;
    let kerf = kerf_of(&wire, &passes, z).map_err(|why| format!("earlier wire cut '{}' cannot be read: {why}", prior.name))?;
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

/// `whole` is `None` to judge `wire` alone: a piece is freed when it
/// lies inside `wire`'s own filled outline. For a tabbed cut's main cut
/// it is the whole path (#8347): a piece the main cut leaves is held only
/// when it joins the clamped plate that the whole path leaves
/// ([`plate_at`]), so a tab that joins it only to steel the kerf and the
/// stock's edge cut off holds nothing.
fn scan(job: &WireJob<'_>, wire: &Wire, whole: Option<&Wire>, passes: &[Pass], opening: bool) -> Result<Scan, WireFinding> {
    let unreadable = |why: String| WireFinding::Unreadable(format!("the slug cannot be judged - {why}"));
    let kerf_at = |z: f64, material: &Region, stock: Option<&Region>| -> Result<(Region, Hold), String> {
        let kerf = kerf_of(wire, passes, z)?;
        let hold = match whole {
            None => Hold::Outside(Region::new(kerf.loops().iter().filter(|l| l.area() > 0.0).cloned().collect()).map_err(|e| e.to_string())?),
            Some(w) => {
                let whole_kerf = kerf_of(w, passes, z)?;
                let plate = plate_at(material, &whole_kerf, &kerf_hull(&whole_kerf)?)?;
                let taken = material.area() - material.difference(&whole_kerf).map_err(|e| e.to_string())?.area();
                let firm = match stock {
                    Some(st) => {
                        let d = 2.0 * widest(passes);
                        let eroded = st.offset(-d).map_err(|e| e.to_string())?;
                        let grown = whole_kerf.offset(d).map_err(|e| e.to_string())?;
                        Some(eroded.difference(&grown).map_err(|e| e.to_string())?)
                    }
                    None => None,
                };
                Hold::Plate { plate, taken, firm }
            }
        };
        Ok((kerf, hold))
    };
    let mut out = Scan { first: Vec::new(), flag: None, any: None, any_product: false, unanchored: None };
    let mut reported = false;
    for s in &job.sections {
        let material = match &s.stock {
            Some(st) => s.part.union(st),
            None => Ok(s.part.clone()),
        };
        let product = match (opening, &s.stock) {
            (false, _) => Ok(s.part.clone()),
            (true, Some(st)) => st.difference(&s.part),
            (true, None) => Ok(Region::empty()),
        };
        if material.as_ref().is_ok_and(Region::is_empty) {
            continue;
        }
        let (freed, unanchored) = match (material, product) {
            (Ok(m), Ok(p)) => kerf_at(s.z, &m, s.stock.as_ref()).and_then(|(kerf, hold)| freed_at(&m, &p, &kerf, &hold, s.z)),
            (Err(e), _) | (_, Err(e)) => Err(e.to_string()),
        }
        .map_err(unreadable)?;
        if !reported {
            out.first.clone_from(&freed);
            reported = true;
        }
        out.any_product |= freed.iter().any(|f| f.product_area > SLUG_AREA_TOL);
        if out.any.is_none() {
            out.any = freed.first().map(|f| (s.z, f.at));
        }
        if out.unanchored.is_none() {
            out.unanchored = unanchored.map(|(why, at)| (s.z, why, at));
        }
        if out.flag.is_some() {
            continue;
        }
        out.flag = match job.side {
            // An open run or a centre slit closes no slug (#1109,
            // #3216): `judge` never asks.
            CutSide::Open | CutSide::Centre => None,
            _ if job.burnout => freed.first().map(|f| WireFinding::Core { z: s.z, at: f.at, area: f.area }),
            _ if freed.is_empty() => Some(WireFinding::NothingFreed { z: s.z }),
            CutSide::Die => freed.iter().find(|f| f.product_area > SLUG_AREA_TOL).map(|f| WireFinding::WrongSlug {
                z: s.z,
                side: CutSide::Die,
                at: f.at,
                product_area: f.product_area,
            }),
            CutSide::Punch => freed.iter().all(|f| f.product_area <= SLUG_AREA_TOL).then(|| WireFinding::WrongSlug {
                z: s.z,
                side: CutSide::Punch,
                at: freed.first().map_or(Point2::new(0.0, 0.0), |f| f.at),
                product_area: 0.0,
            }),
        };
    }
    Ok(out)
}

/// Run the slug law (#534) with the hold law (#539): a tabbed cut's
/// main cut must free nothing and its whole path frees the stated
/// piece; an untabbed cut's freed piece must be captured.
pub(super) fn judge(job: &WireJob<'_>, wire: &Wire, passes: &[Pass], opening: bool, v: &mut WireVerdict) {
    if let Some(m) = job.cutoff_from {
        let Some(main) = wire.prefix(m + 1) else {
            return v.findings.push(WireFinding::Unreadable(format!("the tab cut-off's start (move {m}) is past the path")));
        };
        match scan(job, &main, Some(wire), passes, opening) {
            Err(f) => return v.findings.push(f),
            Ok(s) => {
                if let Some((z, at)) = s.any {
                    return v.findings.push(WireFinding::TabsDoNotHold { z, at, scrap: job.side == CutSide::Punch && !s.any_product });
                }
                // Nothing frees, but the piece that carries the product
                // hangs on steel that does not count (#8347): refuse.
                if let Some((z, why, at)) = s.unanchored {
                    return v.findings.push(match why {
                        Weak::Split => WireFinding::HeldByCutOffSteel { z, at },
                        Weak::Thin => WireFinding::HeldByThinSteel { z, at },
                    });
                }
            }
        }
        v.held = true;
    }
    let s = match scan(job, wire, None, passes, opening) {
        Ok(s) => s,
        Err(f) => return v.findings.push(f),
    };
    v.slugs = s.first;
    if let Some(f) = s.flag {
        return v.findings.push(f);
    }
    if job.cutoff_from.is_none() && !job.burnout {
        if job.capture {
            v.captured = true;
        } else if let Some((z, at)) = s.any {
            v.findings.push(WireFinding::Unsupported { z, side: job.side, at });
        }
    }
}
