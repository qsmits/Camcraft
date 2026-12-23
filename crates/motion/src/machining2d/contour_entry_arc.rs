//! Vertical-plane arc entries for 2D Contour (`wall_arc_to` on the wall
//! side and `bore_arc_entry` on the bore side), with pre-stepping when
//! an earlier level left the arc lane uncut or narrower.
//!
//! Provenance: the vertical-plane arc lead-in of general machining
//! practice (RS-274 / ISO 6983 circular interpolation in a vertical
//! plane, posted as one G18/G19 arc or as chords - see `entry_arc`) and
//! stepdown-bounded pre-clearing; legality is `lead_fit`'s sampled room
//! law and `slots::chord_clears`. No vendor material consulted.

use crate::cl::{MoveKind, PathBuilder};
use crate::entry::Entry3D;
use crate::entry_arc::{ArcLead, arc_lead_at_radius, arc_lead_swept, push_arc_lead, push_vertical_arc, seg_dir};
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;

use super::arcs::Seg;
use super::contour::ContourParams;
use super::contour_entry::Engage;
use super::lead_fit::{segs_hold, slack};
use super::ring::dist;

/// The plane the wall-side arc descends from on level `zi`: the level
/// above (its floor), or - on the first level - one stepdown over it,
/// air by the generator's contract (nothing is engaged above `top_z`),
/// held under the hop plane (clearance where the hop plane IS the top).
pub(super) fn wall_arc_top(p: &ContourParams, zs: &[f64], zi: usize, hop_z: f64) -> f64 {
    match zi.checked_sub(1).and_then(|i| zs.get(i)) {
        Some(&above) => above,
        None => {
            let z = zs.first().copied().unwrap_or(p.top_z);
            let cap = if hop_z > z { hop_z } else { p.clearance_z };
            (z + p.stepdown).min(cap)
        }
    }
}

/// Intermediate depth steps from `lane_top` down to `z_top` in increments
/// of at most `stepdown`, when `lane_top > z_top + 1e-6`.
fn arc_pre_steps(lane_top: f64, z_top: f64, stepdown: f64) -> Vec<f64> {
    let mut out = Vec::new();
    if !(lane_top.is_finite() && z_top.is_finite() && stepdown.is_finite() && stepdown > 0.0) {
        return out;
    }
    let mut cur = lane_top;
    while cur > z_top + 1e-6 {
        let next = (cur - stepdown).max(z_top);
        if next >= cur - 1e-9 {
            break;
        }
        out.push(next);
        cur = next;
    }
    out
}

/// #8267: the XY lane opened by the last `Arc` descent on a ring.
#[derive(Clone, Copy)]
pub(super) struct OpenedArc {
    pub e2: Point2,
    pub start: Point2,
    pub radius: f64,
    pub top: f64,
    pub z: f64,
}

impl OpenedArc {
    fn from_lead(e2: Point2, arc: &ArcLead, z: f64) -> Self {
        Self { e2, start: arc.start, radius: arc.radius, top: arc.top, z }
    }

    fn covers_wall(self, e2: Point2, arc: &ArcLead) -> bool {
        dist(self.e2, e2) <= 1e-6 && arc.radius <= self.radius + 1e-6 && seg_dist(self.start, self.e2, arc.start) <= 1e-4
    }

    fn covers_bore(self, e2: Point2, arc: &ArcLead, mat_top: f64, z: f64, stepdown: f64) -> bool {
        if dist(self.e2, e2) > 1e-6 || arc.radius > self.radius + 1e-6 {
            return false;
        }
        if seg_dist(self.start, self.e2, arc.start) <= 1e-4 {
            return true;
        }
        self.top >= mat_top - 1e-6
            && arc.top >= mat_top - 1e-6
            && self.z - z <= stepdown + 1e-6
            && seg_dist(arc.start, e2, self.start) <= 1e-4
    }
}

/// The distance from `q` to the segment `a -> b`.
pub(super) fn seg_dist(a: Point2, b: Point2, q: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 && l2.is_finite() { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    dist(Point2::new(a.x + dx * t, a.y + dy * t), q)
}

/// Fit one wall-side arc entry without mutating the path.
fn wall_arc_fit(eng: &Engage, e2: Point2, z: f64, z_top: f64, first: Option<&Seg>) -> Result<ArcLead, &'static str> {
    let p = eng.p;
    let tol = slack(p);
    let holds = |a: Point2, q: Point2| segs_hold(eng.legal, a, &[Seg::Line(vec![q])], tol);
    let dir = first.and_then(|s| seg_dir(e2, s)).ok_or("the first cut has no direction to be tangent to")?;
    let a = &p.links.approach;
    let r = a.arc_nominal(p.tool_diameter);
    arc_lead_swept(e2, dir, z_top, z, r, a.arc_sweep_rad(), p.tolerance, holds)
}

/// Emit one fitted wall-side arc entry onto `b`.
fn wall_arc_push(b: &mut PathBuilder, eng: &Engage, z_top: f64, hop_z: f64, arc: &ArcLead) {
    let p = eng.p;
    let a = &p.links.approach;
    let s = arc.start;
    let cur = b.at();
    let lift = cur.z.max(hop_z);
    b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, lift), None);
    b.push(MoveKind::Rapid, Point3::new(s.x, s.y, lift), None);
    // #1559: over carried stock the rapid stops at the plunge height
    // above it; the plunge below feeds the rest.
    let over = if a.carries_stock(p.top_z) { p.entry_top() + a.plunge_height } else { p.top_z };
    let air = z_top.max(over).min(lift);
    b.push(MoveKind::Rapid, Point3::new(s.x, s.y, air), None);
    // The axial part of the drop (to the arc's top, under a sweep cap
    // lower still) answers the one plunge law (`plunge_law`).
    super::contour_link::guard(b, p, s, arc.top.min(z_top), p.entry_top(), "the arc entry's axial drop");
    if z_top < air {
        // #6262: this plunge is the wall arc's own drop, at the new arc
        // start, from the rapid's stop down to the arc. A centre-cutting
        // tool may take it; when that column is uncut it is a named
        // stand-in, the same note the ring link writes (#6254). The guard
        // above already refused a tool that may not plunge, and that
        // refusal is not also a stand-in.
        let tool_r = p.tool_diameter * 0.5;
        if a.center_cutting && p.over_stock(s) && crate::plunge_law::into_solid(b, s, z_top, p.entry_top(), tool_r) {
            super::entry_warn::contour_stand_in_dive(b, Entry3D::Arc, s, z_top);
        }
        b.push(MoveKind::Plunge, Point3::new(s.x, s.y, z_top), Some(p.plunge_feed));
    }
    push_vertical_arc(b, arc, a.descent_feed(p.feed), a.plunge(p.plunge_feed));
}

/// The wall-side arc entry (an outside wall, or the ring of a hole in
/// the section): a circular ramp in the vertical plane of the lead-in's
/// first move, tangent to it at `(e2, z)`, descending from `z_top`.
///
/// #8267: when a lower level enters by `wall_arc` after an upper level
/// used a different entry (or a narrower / shifted arc), the arc lane
/// above `z_top` is still uncut; pre-step it in increments of `stepdown`
/// before descending from `z_top` to `z`. Nothing is pushed on `Err`:
/// the caller substitutes and says why.
#[allow(clippy::too_many_arguments)]
pub(super) fn wall_arc_to(
    b: &mut PathBuilder,
    eng: &Engage,
    opened: &mut Option<OpenedArc>,
    e2: Point2,
    z: f64,
    z_top: f64,
    rzi: usize,
    hop_z: f64,
    first: Option<&Seg>,
) -> Result<(), &'static str> {
    let target = wall_arc_fit(eng, e2, z, z_top, first)?;
    let p = eng.p;
    let lane_top = if rzi == 0 {
        z_top
    } else {
        opened.filter(|o| o.covers_wall(e2, &target)).map_or_else(|| p.entry_top(), |o| o.z)
    };
    let mut pairs = Vec::new();
    if lane_top > z_top + 1e-6 && p.stepdown.is_finite() && p.stepdown > 0.0 {
        let mut bots = Vec::new();
        let mut cur = z_top;
        while cur < lane_top - 1e-6 {
            bots.push(cur);
            cur += p.stepdown;
        }
        bots.reverse();
        let lift = b.at().z.max(hop_z);
        for (i, &bot) in bots.iter().enumerate() {
            let top = if i == 0 {
                (bot + (z_top - z).max(p.stepdown)).min(lift.max(lane_top)).max(lane_top)
            } else {
                bots[i - 1]
            };
            pairs.push((top, bot));
        }
    }
    let tol = slack(p);
    let holds = |a: Point2, q: Point2| segs_hold(eng.legal, a, &[Seg::Line(vec![q])], tol);
    let t_dir = Point2::new(e2.x - target.start.x, e2.y - target.start.y);
    let a = &p.links.approach;
    let mut arcs = Vec::with_capacity(pairs.len() + 1);
    for &(top, bot) in &pairs {
        arcs.push((top, arc_lead_at_radius(e2, t_dir, top, bot, target.radius, a.arc_sweep_rad(), p.tolerance, holds)?));
    }
    arcs.push((z_top, target));
    for (top, arc) in &arcs {
        wall_arc_push(b, eng, *top, hop_z, arc);
    }
    if let Some((_, last)) = arcs.last() {
        *opened = Some(OpenedArc::from_lead(e2, last, z));
    }
    Ok(())
}

/// #8267: bore-side `Entry3D::Arc` fit-and-push with optional pre-stepping
/// when an upper level left the arc lane uncut or narrower.
#[allow(clippy::too_many_arguments)]
pub(super) fn bore_arc_entry(
    b: &mut PathBuilder,
    p: &ContourParams,
    center: &Region,
    opened: Option<OpenedArc>,
    e2: Point2,
    z: f64,
    prev_z: f64,
    tz: f64,
    zf: f64,
    mat_top: f64,
    first_entry: bool,
    rzi: usize,
    first: Option<&Seg>,
) -> Result<OpenedArc, &'static str> {
    let a = &p.links.approach;
    let dir = first.and_then(|s| seg_dir(e2, s)).ok_or("the first cut has no direction to be tangent to")?;
    let ok = |s, q| super::slots::chord_clears(center, s, q);
    let step = (prev_z - z).max(0.0);
    let reuse_radius = if !first_entry && rzi > 0 && a.center_cutting && a.arc_sweep_rad() == 0.0 {
        opened
            .filter(|o| dist(o.e2, e2) <= 1e-6 && o.radius >= step - 1e-6)
            .map(|o| o.radius)
    } else {
        None
    };
    let (r, max_sweep) = match reuse_radius {
        Some(prev_r) => (prev_r, std::f64::consts::FRAC_PI_2),
        None => (a.arc_nominal(p.tool_diameter), a.arc_sweep_rad()),
    };
    let l = arc_lead_swept(e2, dir, zf, z, r, max_sweep, p.tolerance, ok)?;
    let mut mids = Vec::new();
    if !first_entry && rzi > 0 && prev_z < mat_top - 1e-6 {
        let lane_top = opened.filter(|o| o.covers_bore(e2, &l, mat_top, z, p.stepdown)).map_or(mat_top, |o| o.z);
        let l_dir = Point2::new(e2.x - l.start.x, e2.y - l.start.y);
        for z_mid in arc_pre_steps(lane_top, prev_z, p.stepdown) {
            if z_mid < zf - 1e-6 {
                mids.push(arc_lead_at_radius(e2, l_dir, zf, z_mid, l.radius, max_sweep, p.tolerance, ok)?);
            }
        }
    }
    let (fd, pf) = (a.descent_feed(p.feed), a.plunge(p.plunge_feed));
    for (step, is_pre) in mids.iter().map(|m| (m, true)).chain(std::iter::once((&l, false))) {
        if step.top < zf {
            super::contour_link::guard(b, p, step.start, step.top, mat_top, "the arc entry's axial drop");
        }
        push_arc_lead(b, step, tz, zf, fd, pf);
        if is_pre {
            let at = b.at();
            b.push(MoveKind::Rapid, Point3::new(at.x, at.y, tz), None);
        }
    }
    Ok(OpenedArc::from_lead(e2, &l, z))
}
