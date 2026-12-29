//! The whole tool of the V2 Circular (#4888) against the wall that stands
//! beside it and against the fixtures.
//! Provenance: our own design record `docs/decisions/4888-v2-circular.md`;
//! the reach of a disc whose centre stays in a circle is elementary plane
//! geometry.

use super::path::Start;
use super::{CircularV2Job, refuse};
use crate::geo2d::Point2;
use crate::machining2d::face::GenError;
use crate::machining2d::{Band, CircularParams, Obstacle};
use crate::plunge_law::CORE;

/// The first band above the flute that is wider than the cutter and goes down to the stock beside the hole when the tip is
/// at `tip`, with the top of that stock: contact counts, as in the shared shank law. The stock is taken as solid up to the
/// highest top that the band can reach, so a rib beside a hole that was faced lower is never missed.
pub(super) fn too_wide<'b>(
    mut reached: impl Iterator<Item = (&'b Band, f64)>,
    tip: f64,
    r: f64,
) -> Option<(&'b Band, f64)> {
    reached.find(|(b, stock)| tip + b.lo <= stock + 1e-6 && b.r > r + 1e-6)
}

/// The whole tool against the wall that stands beside it: each bite within the flute, and no band above the flute in the
/// wall. A floor under the stock counts: the edge must reach from the tip up to the top of the bite.
pub(super) fn assembly(
    job: &CircularV2Job<'_>,
    levels: &[(f64, f64)],
    r: f64,
) -> Result<(), GenError> {
    let Some(flute) = &job.flute else {
        return Err(refuse(
            "needs the flute of the tool: its length is the usable edge, and none is known",
        ));
    };
    let or_run = if job.below > 0.0 {
        ", or a smaller Break-through"
    } else {
        ""
    };
    for &(z, top) in levels {
        let bite = top - z;
        if bite > flute.hi + 1e-6 {
            return Err(refuse(&format!(
                "cannot cut a level of {bite:.3} mm at Z{z:.3}: it is deeper than the flute ({:.3} mm). Use a smaller stepdown{or_run}",
                flute.hi
            )));
        }
        if let Some((b, stock)) = too_wide(job.reached(), z, r) {
            return Err(refuse(&format!(
                "cannot cut at Z{z:.3}: the {} (Ø{:.1}) is {:.3} mm too wide for the hole, from Z{:.3} up, and the stock beside the hole stands up to Z{:.3}. Use a tool with a longer flute or a neck{or_run}",
                b.name,
                2.0 * b.r,
                b.r - r,
                z + b.lo,
                stock
            )));
        }
    }
    Ok(())
}

/// The first fixture in the reach of a band: the tool centre goes up to `rc` from `at`, at each height from `tip` to the
/// clearance plane. Contact counts (but the tip may run on the plane of what lies under the floor), and a clamp over the
/// floor is as much in the way as one beside it. A box with a side that is no number hides nothing: it is a hit.
pub(super) fn in_reach<'b, 'o>(
    flute: &'b Band,
    bands: &'b [Band],
    obstacles: &'o [Obstacle],
    at: Point2,
    tip: f64,
    rc: f64,
) -> Option<(&'b Band, &'o Obstacle)> {
    obstacles.iter().find_map(|o| {
        let [x0, y0, _, x1, y1, top] = o.bx;
        let gap = (x0 - at.x)
            .max(at.x - x1)
            .max(0.0)
            .hypot((y0 - at.y).max(at.y - y1).max(0.0));
        let meets = |b: &Band| {
            (tip + b.lo < top - 1e-6 || (b.lo > 0.0 && tip + b.lo <= top + 1e-6))
                && gap <= rc + b.r + 1e-6
        };
        let hit = std::iter::once(flute).chain(bands).find(|b| meets(b));
        hit.or_else(|| (!o.bx.iter().all(|v| v.is_finite())).then_some(flute))
            .map(|b| (b, o))
    })
}

/// No fixture stands in the reach of the tool.
pub(super) fn steel(p: &CircularParams, job: &CircularV2Job<'_>, rc: f64) -> Result<(), GenError> {
    let hit = job
        .flute
        .as_ref()
        .and_then(|f| in_reach(f, job.bands, job.obstacles, p.center, p.bottom_z, rc));
    match hit {
        Some((b, o)) => Err(refuse(&format!(
            "cannot keep the {} (Ø{:.1}) off the {}: it stands in the reach of the tool",
            b.name,
            2.0 * b.r,
            o.who
        ))),
        None => Ok(()),
    }
}

/// The entry against the end cutting edges: a tool that does not cut at its centre takes no plunge, and a helix so small
/// that the dead centre rubs over the core is refused.
pub(super) fn centre_law(p: &CircularParams, start: Start) -> Result<(), GenError> {
    let (r, cuts) = (0.5 * p.tool_diameter, p.links.approach.center_cutting);
    match start {
        Start::Plunge if !cuts => Err(refuse(
            "cannot plunge this tool: it does not cut at its centre. Set Entry to Helix",
        )),
        Start::Helix(h) if h > r + 1e-9 => Err(refuse(&format!(
            "cannot use a helix of radius {h:.3} mm: over the tool radius ({r:.3} mm) a core stays standing"
        ))),
        Start::Helix(h) if !cuts && h < CORE * r - 1e-9 => Err(refuse(&format!(
            "cannot use a helix of radius {h:.3} mm: this tool does not cut at its centre, so its helix needs a radius of {:.3} mm or more",
            CORE * r
        ))),
        _ => Ok(()),
    }
}
