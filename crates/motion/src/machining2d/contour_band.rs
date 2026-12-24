//! Prepared contour band geometry (`PreparedBand`, `prepare_band`),
//! split out of `contour.rs` to keep source files under 400 lines.
//!
//! Provenance: standard 2D offset contouring region preparation
//! (see `contour.rs`); no vendor material consulted.

use crate::geo2d::{Loop, Point2, Region};

use super::contour::{ContourParams, Side};
use super::contour_comp;
use super::face::GenError;

/// Offset loops, programmed region and walking polylines prepared for one
/// contour band; shared with `contour_whole`.
pub(super) struct PreparedBand {
    pub center: Region,
    pub prog: Option<Region>,
    pub loops: Vec<Loop>,
    pub plan: Vec<Vec<Point2>>,
    /// The lead room's region when it is not `center`: `center` with the
    /// rings that another band cuts on a shared level fenced off (#2677).
    pub room: Option<Region>,
    /// #2562: the tab cores of the bands below, which this band's cuts keep off (`tab_band`).
    pub below: Vec<Vec<Point2>>,
    pub prior: Vec<crate::cl::Move>, // #7158: the moves of the bands cut before this one (`helix_onto` reads them)
}

/// When a tool bridges a narrow opening, its offset can enclose an
/// air pocket. It is not reachable by following the outside. Leave the
/// full centre region and programmed geometry in place for clearance.
pub(super) fn whole_band(
    region: &Region, p: &ContourParams, exterior: bool, notes: &mut Vec<String>,
) -> Result<PreparedBand, GenError> {
    let mut band = prepare_band(region, p)?;
    if exterior && band.loops.iter().any(|l| !l.is_ccw()) {
        // A separate island inside the chamber has positive winding,
        // too. Keep only outermost loops of the normalized offset.
        let sealed = band.loops.iter().filter(|l| !l.is_ccw())
            .map(|l| Region::new(vec![l.clone()])).collect::<Result<Vec<_>, _>>()?;
        let (loops, plan) = band.loops.into_iter().zip(band.plan)
            .filter(|(l, _)| l.is_ccw() && l.points().first().is_some_and(|&point| {
                !sealed.iter().any(|hole| hole.contains(point))
            })).unzip();
        band.loops = loops;
        band.plan = plan;
        super::contour_entry::say(notes, "Outside only: the cutter closes a narrow neck. Interior loops were skipped.".into());
    }
    Ok(band)
}

pub(super) fn prepare_band(region: &Region, p: &ContourParams) -> Result<PreparedBand, GenError> {
    if region.is_empty() {
        return Err(GenError::Empty("empty footprint".into()));
    }
    let r = p.tool_diameter * 0.5;
    let inside = p.side == Side::Inside;
    let d = r + p.stock_to_leave;
    let center = region.offset(if inside { -d } else { d })?;
    if center.is_empty() {
        return Err(GenError::Empty(if inside {
            "the bore is narrower than the tool - switch Side to Outside or pick a smaller tool"
                .into()
        } else {
            "offset boundary collapsed".into()
        }));
    }
    // The contour the post programs under G41/G42 (M13.11): the part
    // at the stock to leave; `None` for every path cut in computer.
    let prog = contour_comp::programmed_region(region, p)?;
    let mut loops: Vec<Loop> = center.loops().to_vec();
    loops.sort_by(|a, b| b.area().abs().total_cmp(&a.area().abs()));
    // The rings every level plans to walk, as closed polylines - the
    // link chords of M8.1's plan law get proven against these. Tabbed
    // levels walk a subset, which errs conservative: an unproven chord
    // hops rather than dragging across a ring line.
    let plan = loops
        .iter()
        .map(|l| {
            let mut v: Vec<Point2> = super::ring::walked(l.points(), p.climb == inside, inside);
            if v.len() > 1 {
                let (first, last) = (v[0], v[v.len() - 1]);
                if first.x != last.x || first.y != last.y {
                    v.push(first);
                }
            }
            v
        })
        .collect();
    Ok(PreparedBand { center, prog, loops, plan, room: None, below: Vec::new(), prior: Vec::new() })
}
