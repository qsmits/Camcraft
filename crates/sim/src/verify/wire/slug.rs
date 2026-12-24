//! The slug law (#534, #290 D7): what drops free when the wire's cut
//! closes, by region connectivity. The kerf region (the disc of the
//! kerf offset swept along the wire path) is taken out of the material
//! section; the connected pieces left that lie inside the cut's filled
//! outline are freed, the rest stay held by the stock's outside. With
//! a stock stated, a piece the kerf parts from the clamped plate is
//! freed too, enclosed or not, when it carries the product or lies in
//! the whole cut's outline; any other such piece is scrap, said but
//! not refused (`plate`, #8347).
//! Provenance: polygon booleans and the disc sweep of `geo2d`
//! (clipper2) over the public reading of a closed wire cut (the
//! enclosed region is cut free: a die's slug, or the punch itself).
//! Our own code.

use super::passes::Pass;
use super::{link_min, CutSide, Link, PlateEdge, Wire, WireFinding, WireJob, WireVerdict, SLUG_AREA_TOL};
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
pub(super) fn components(r: &Region) -> Result<Vec<Region>, String> {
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
pub(super) fn plate_at(material: &Region, whole_kerf: &Region, hull: &Region) -> Result<Region, String> {
    let e = |e: crate::geo2d::GeoError| e.to_string();
    let mut plate = Region::empty();
    for piece in components(&material.difference(whole_kerf).map_err(e)?)? {
        if piece.difference(hull).map_err(e)?.area() > SLUG_AREA_TOL {
            plate = plate.union(&piece).map_err(e)?;
        }
    }
    Ok(plate)
}

/// A freed piece with the plate edge that parts it and the steel left
/// to the plate when too thin a link joins it (#8347).
/// And the names of the earlier cuts it stands on, when it does.
type Said = (Slug, Option<PlateEdge>, Option<Link>, Option<String>);

/// One height's cut: its kerf, the kerf's filled outline, and the
/// filled outline of the whole path (#8347: what the cut is meant to
/// enclose - the punch or the slug - even while a tab gap leaves it
/// open).
struct Cut<'a> {
    kerf: Region,
    fill: Region,
    whole: Region,
    /// The earlier cuts of the plate and their names (#8347).
    plate: Option<Region>,
    earlier: Option<&'a (Region, String)>,
}

/// What one height frees: each piece with the plate edge that parts it
/// (`None`: the cut frees it), the scrap the plate edge parts that
/// holds none of the product and lies outside the whole cut, and
/// whether the plate edge was judged (a stock section stated).
struct Freed {
    said: Vec<Said>,
    scrap: Vec<Slug>,
    judged: bool,
    loose_scrap: Option<Point2>,
}

/// The pieces freed at one height, or why they cannot be read.
/// `stock`: the stock's section and the least link (the wire's diameter).
fn freed_at(material: &Region, product: &Region, cut: &Cut<'_>, stock: Option<(&Region, f64)>, z: f64) -> Result<Freed, String> {
    let e = |e: crate::geo2d::GeoError| e.to_string();
    let rest = material.difference(&cut.kerf).map_err(e)?;
    let mut pieces = Vec::new();
    let mut loose_scrap = None;
    let mut detached = Vec::new();
    for piece in components(&rest)? {
        // #8347: a tab joining only a plug inside the kerf hull holds
        // nothing, even where the edge/link test finds no thin bridge.
        if let Some(plate) = &cut.plate
            && piece.area() > SLUG_AREA_TOL
            && piece.intersect(plate).map_err(e)?.area() <= SLUG_AREA_TOL
        {
            if piece.intersect(product).map_err(e)?.area() <= SLUG_AREA_TOL {
                loose_scrap.get_or_insert_with(|| centre(&piece));
            } else {
                detached.push(piece.clone());
            }
        }
        if piece.area() > SLUG_AREA_TOL && piece.difference(&cut.fill).map_err(e)?.area() <= SLUG_AREA_TOL {
            pieces.push((piece, None, None, None));
        }
    }
    // #8347: what the kerf parts from the clamped plate drops too; a
    // piece the closed outline already frees is said once.
    let loose = match stock {
        Some((st, link)) => super::plate::loose(&rest, st, &cut.whole, link)?,
        None => None,
    };
    let judged = loose.is_some();
    let plate_core = loose.as_ref().and_then(|l| l.plate.clone());
    let slug = |piece: &Region| -> Result<Slug, String> {
        let product_area = piece.intersect(product).map_err(e)?.area();
        Ok(Slug { z, area: piece.area(), at: centre(piece), product_area })
    };
    let mut scrap = Vec::new();
    for (l, core) in loose.map(|l| l.pieces).into_iter().flatten() {
        let mut said = false;
        for (p, ..) in &pieces {
            said |= p.intersect(&l).map_err(e)?.area() > SLUG_AREA_TOL;
        }
        if said {
            continue;
        }
        // Only a piece that carries the product, or lies in what the
        // whole cut encloses (a die's slug), is the cut's to hold.
        let carries = l.intersect(product).map_err(e)?.area() > SLUG_AREA_TOL || l.intersect(&cut.whole).map_err(e)?.area() > SLUG_AREA_TOL;
        if carries {
            let edge = stock.and_then(|(st, _)| super::plate::edge_of(&l, st));
            let link = match (stock, &plate_core) {
                (Some((_, link)), Some(plate)) => super::plate::link_of(&rest, &core, plate, link)?,
                _ => None,
            };
            // An earlier cut of the plate it stands on is named, not
            // read as a plate edge.
            let mut by = None;
            if let Some((t, names)) = cut.earlier
                && l.offset(super::plate::ON).map_err(e)?.intersect(t).map_err(e)?.area() > 1e-9
            {
                by = Some(names.clone());
            }
            pieces.push((l, edge, link, by));
        } else {
            scrap.push(slug(&l)?);
        }
    }
    for piece in detached {
        let mut named = false;
        for (p, ..) in &pieces {
            named |= p.intersect(&piece).map_err(e)?.area() > SLUG_AREA_TOL;
        }
        if !named {
            pieces.push((piece, None, None, None));
        }
    }
    let mut said = Vec::new();
    for (piece, edge, link, by) in pieces {
        said.push((slug(&piece)?, edge, link, by));
    }
    Ok(Freed { said, scrap, judged, loose_scrap })
}

/// The kerf at one height: the wire's own section there (#536 - a
/// vertical wire's is the same at every height), each pass swept by its
/// own kerf offset and joined (#538); and its filled outline.
pub(super) fn kerf_at(wire: &Wire, passes: &[Pass], z: f64) -> Result<(Region, Region), String> {
    let pts = wire.at(z);
    let mut kerf: Option<Region> = None;
    for p in passes {
        let Some(run) = p.of(&pts) else { continue };
        let r = Region::sweep(&[run.to_vec()], p.k).map_err(|e| e.to_string())?;
        kerf = Some(match kerf {
            None => r,
            Some(acc) => acc.union(&r).map_err(|e| e.to_string())?,
        });
    }
    let kerf = kerf.ok_or_else(|| "the path has no pass".to_owned())?;
    let fill = Region::new(kerf.loops().iter().filter(|l| l.area() > 0.0).cloned().collect()).map_err(|e| e.to_string())?;
    Ok((kerf, fill))
}

/// The first freed piece: its height, its middle and its words (`Said`).
type First = (f64, Point2, Option<PlateEdge>, Option<Link>, Option<String>);

/// One pass of the slug law over `wire`: the pieces freed at the
/// lowest height holding material, the first height's flag, and the
/// first piece freed at any height.
struct Scan {
    first: Vec<Slug>,
    flag: Option<WireFinding>,
    any: Option<First>,
    any_product: bool,
    loose_scrap: Option<(f64, Point2)>,
    /// The plate edge was judged at some height (#8347).
    plate: bool,
    /// The scrap parted at the first height that holds material.
    scrap: Vec<Slug>,
}

fn scan(job: &WireJob<'_>, wire: &Wire, whole: Option<&Wire>, passes: &[Pass], opening: bool) -> Result<Scan, WireFinding> {
    let unreadable = |why: String| WireFinding::Unreadable(format!("the slug cannot be judged - {why}"));
    let mut out = Scan { first: Vec::new(), flag: None, any: None, any_product: false, loose_scrap: None, plate: false, scrap: Vec::new() };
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
        let (kerf, fill) = kerf_at(wire, passes, s.z).map_err(unreadable)?;
        let (plate, enclosed) = if let Some(w) = whole {
            let (whole_kerf, enclosed) = kerf_at(w, passes, s.z).map_err(unreadable)?;
            let pts: Vec<Point2> = whole_kerf.loops().iter().flat_map(|l| l.points().iter().copied()).collect();
            let hull = Loop::convex_hull(&pts).map_err(|e| unreadable(e.to_string()))?
                .ok_or_else(|| unreadable("the kerf encloses no area".to_owned()))?;
            let hull = Region::new(vec![hull]).map_err(|e| unreadable(e.to_string()))?;
            let m = material.as_ref().map_err(|e| unreadable(e.to_string()))?;
            (Some(plate_at(m, &whole_kerf, &hull).map_err(unreadable)?), enclosed)
        } else {
            (None, fill.clone())
        };
        let cut = Cut { kerf, fill, plate, whole: enclosed, earlier: job.earlier.as_ref() };
        // #8347: the least link is the wire's diameter; not known, the
        // plate is not judged at a guess.
        let stock = match s.stock.as_ref() {
            Some(st) => Some((st, link_min(job.wire_diameter).map_err(unreadable)?)),
            None => None,
        };
        let Freed { said, scrap, judged, loose_scrap } = match (material, product) {
            (Ok(m), Ok(p)) => freed_at(&m, &p, &cut, stock, s.z),
            (Err(e), _) | (_, Err(e)) => Err(e.to_string()),
        }
        .map_err(unreadable)?;
        out.plate |= judged;
        if out.loose_scrap.is_none() {
            out.loose_scrap = loose_scrap.map(|at| (s.z, at));
        }
        let any = said.first().map(|(f, edge, link, by)| (s.z, f.at, *edge, *link, by.clone()));
        let freed: Vec<Slug> = said.into_iter().map(|(f, ..)| f).collect();
        if !reported {
            out.first.clone_from(&freed);
            out.scrap = scrap;
            reported = true;
        }
        out.any_product |= freed.iter().any(|f| f.product_area > SLUG_AREA_TOL);
        if out.any.is_none() {
            out.any = any;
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
    if let Some(m) = job.tabbed.as_ref().map(|t| t.cutoff.start) {
        let Some(main) = wire.prefix(m + 1) else {
            return v.findings.push(WireFinding::Unreadable(format!("the tab cut-off's start (move {m}) is past the path")));
        };
        match scan(job, &main, Some(wire), passes, opening) {
            Err(f) => return v.findings.push(f),
            Ok(s) => {
                v.plate = s.plate;
                // A separated strip inside the kerf hull refuses even
                // when another check already found a broken link.
                if let Some((z, at)) = s.loose_scrap
                    && (s.any.is_none() || (job.side == CutSide::Punch && s.any_product))
                {
                    v.findings.push(WireFinding::TabsDoNotHold { z, at, edge: None, link: None, by: None, scrap: job.side == CutSide::Punch });
                    if s.any.is_none() {
                        return;
                    }
                }
                if let Some((z, at, edge, link, by)) = s.any {
                    return v.findings.push(WireFinding::TabsDoNotHold { z, at, edge, link, by, scrap: job.side == CutSide::Punch && !s.any_product });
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
    v.scrap = s.scrap;
    v.plate |= s.plate;
    if let Some(f) = s.flag {
        return v.findings.push(f);
    }
    if job.tabbed.is_none() && !job.burnout {
        if job.capture {
            v.captured = true;
        } else if let Some((z, at, ..)) = s.any {
            v.findings.push(WireFinding::Unsupported { z, side: job.side, at });
        }
    }
}
