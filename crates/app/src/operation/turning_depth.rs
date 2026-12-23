//! #8351: how deep each pass of a nose ride cuts into the material that
//! stands before it, and the finding when that is much more than such a pass
//! is made for - a finish with no rough before it takes the whole bar at
//! once, and every move of it is a clean feed.
//!
//! The reading is one line per station: how far out the bar still stands
//! (inside a hole: how far in), from the revolved stock, the drills ahead,
//! the turning operations ahead and this path's own passes before. An insert
//! takes all the material outside its edge, so a pass leaves the lowest
//! radius that it reached. The depth is measured square to the pass, at the
//! point where the nose touches its wall. A move along a shoulder's face has
//! no radius to measure and is not read.
//!
//! The limits:
//! - to look at: more than [`LIGHT`] for one finishing pass; for a ladder
//!   more than its stepdown, which is the most that each rung may take
//!   (and the nose radius that the rung before left in a shoulder's corner),
//!   read as the thickness of its shell: the least of the depth on radius
//!   and the way to the air along the bar;
//! - held: more than the insert's stated cutting length. The catalog states
//!   half the insert's size there, the low end of the usual rule for a
//!   turning insert (one half to two thirds of the edge). A boring bar
//!   states no edge: its head in uncut stock is already held (#146).
//!
//! Provenance: depth of cut on radius and the share of the edge that may
//! cut - machine-tool handbook practice; the skyline reading is our own. No
//! vendor material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::tools::{Tool, ToolKind};
use crate::turning::profile::Frame;
use crate::verify::{HeavyPass, Warning};

use super::turning_credit::pilots;
use super::turning_holder_scene::{chord, pilot_removed};
use super::turning_outline::Revolved;
use super::turning_rapids::{kerf_of, Meridian, SignedMeridian};
use super::OpParams;

/// The depth on radius that one finishing pass may take unsaid (mm).
const LIGHT: f64 = 1.5;
/// The station pitch of the skyline (mm).
const PITCH: f64 = 0.1;
/// Most stations: a longer bar is read coarser.
const MAX_STATIONS: f64 = 20_000.0;
/// The outlines read this much wide, and the limits this much soft (mm).
const SOFT: f64 = 0.05;

/// A move's meridian chord, (station, signed radius) at each end.
type Seg = ((f64, f64), (f64, f64));

/// The bar's standing skin (outside) or hole (inside) by station.
struct Skyline {
    lo: f64,
    step: f64,
    r: Vec<f64>,
    inside: bool,
}

impl Skyline {
    fn index(&self, s: f64) -> Option<usize> {
        let k = ((s - self.lo) / self.step).round();
        (k >= 0.0 && k < self.r.len() as f64).then_some(k as usize)
    }

    /// How far along the bar (mm) a point at station `s` and radius `r`
    /// stands from the nearest air at its radius, `most` at the most.
    fn along(&self, s: f64, r: f64, most: f64) -> f64 {
        let Some(k) = self.index(s) else { return 0.0 };
        let air = |k: Option<usize>| k.and_then(|k| self.r.get(k)).is_none_or(|&v| if self.inside { v >= r } else { v <= r });
        (1..).map(|n| (n, self.step * n as f64)).find(|&(n, d)| d >= most || air(k.checked_sub(n)) || air(k.checked_add(n))).map_or(most, |(_, d)| d.min(most))
    }

    /// Cut by an edge that rides `p` to `q` (station, radius) with its nose
    /// `nose` and half band `band` round it.
    fn cut(&mut self, p: (f64, f64), q: (f64, f64), nose: f64, band: f64) {
        let hull: Vec<[f64; 2]> = if band > 0.0 {
            vec![[p.1, p.0 - band], [p.1, p.0 + band], [q.1, q.0 + band], [q.1, q.0 - band]]
        } else {
            vec![[p.1, p.0], [q.1, q.0]]
        };
        let (a, b) = (p.0.min(q.0) - nose - band, p.0.max(q.0) + nose + band);
        let first = ((a - self.lo) / self.step).ceil().max(0.0) as usize;
        for k in first..self.r.len() {
            let s = self.lo + self.step * k as f64;
            if s > b {
                break;
            }
            let Some((lo, hi)) = chord(&hull, nose, s) else { continue };
            self.r[k] = if self.inside { self.r[k].max(hi) } else { self.r[k].min(lo.max(0.0)) };
        }
    }
}

/// What a kind's pass may take unsaid, and how it is called.
fn limit(params: &OpParams) -> Option<(f64, HeavyPass)> {
    match params {
        OpParams::ProfileRough { stepdown, .. } | OpParams::MultiPassTurning { stepdown, .. } => {
            Some((*stepdown, HeavyPass::Rough))
        }
        OpParams::BoringTurning { .. } => Some((LIGHT, HeavyPass::Bore)),
        _ => params.nose_ride_tolerance().map(|_| (LIGHT, HeavyPass::Finish)),
    }
}

/// The depth law on `path`: one [`Warning::HeavyCut`] at its deepest move
/// when that is over the kind's limit. Silent for each other kind, and with
/// no readable stock, which the path's own note names.
pub(super) fn judge(params: &OpParams, path: &Toolpath, cx: &Meridian, tool: &Tool, warns: &mut Vec<Warning>) {
    let nose = cx.nose;
    let (Some((limit_mm, by)), Some(stock)) = (limit(params), cx.stock) else { return };
    let Ok(frame) = Frame::about(cx.part) else { return };
    let Some(stock) = Revolved::of(stock, &frame) else { return };
    let sm = SignedMeridian::of(&frame, path);
    let inside = by == HeavyPass::Bore;
    let feeds: Vec<Option<Seg>> = path.moves.iter().map(|m| if m.kind == MoveKind::Rapid { None } else { kerf_of(m, &sm, cx.z_tol) }).collect();
    let (lo, hi) = feeds.iter().flatten().flat_map(|&(p, q)| [p.0, q.0]).fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), s| (l.min(s), h.max(s)));
    if !(lo.is_finite() && hi.is_finite()) {
        return;
    }
    let (lo, hi) = (lo - nose, hi + nose);
    let n = ((hi - lo) / PITCH).ceil().clamp(1.0, MAX_STATIONS);
    let step = (hi - lo) / n;
    let holes = pilots(cx.drills, &sm);
    let mut cuts = Vec::new();
    let r = (0..=n as usize).map(|k| {
        let s = lo + step * k as f64;
        let (hole, skin) = stock.annulus(s);
        if !inside {
            return skin;
        }
        cuts.clear();
        holes.iter().for_each(|p| pilot_removed(p, s, &mut cuts));
        cuts.iter().fold(hole, |r, c| r.max(c.1))
    });
    let mut sky = Skyline { lo, step, r: r.collect(), inside };
    for a in cx.ahead {
        for m in a.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
            // An operation ahead on the other side of the wall is no cut here.
            if let Some((p, q)) = kerf_of(m, &sm, cx.z_tol).filter(|_| a.inside == inside) {
                sky.cut((p.0, p.1.abs()), (q.0, q.1.abs()), a.nose, a.band);
            }
        }
    }
    let mut worst = (0.0f64, 0usize);
    let mut i = 0;
    while i < feeds.len() {
        let end = (i..feeds.len()).find(|&k| path.moves[k].kind == MoveKind::Rapid).unwrap_or(feeds.len());
        // One pass, read against what stood before it began.
        for (at, seg) in feeds.iter().enumerate().take(end).skip(i) {
            let Some((p, q)) = *seg else { continue };
            let (ds, dr) = (q.0 - p.0, q.1.abs() - p.1.abs());
            let len = ds.hypot(dr);
            if len <= 1e-9 || ds.abs() <= 1e-9 {
                continue;
            }
            // The outward normal of the pass: away from the axis, or toward
            // it in a hole. The nose touches its wall on the other side.
            let out = if inside { -1.0 } else { 1.0 };
            let (ns, nr) = (-dr * ds.signum() / len * out, ds.abs() / len * out);
            let k = (len / step).ceil().max(1.0) as usize;
            for j in 0..=k {
                let t = j as f64 / k as f64;
                let (s, r) = (p.0 + ds * t - ns * nose, p.1.abs() + dr * t - nr * nose);
                let Some(stands) = sky.index(s).map(|k| sky.r[k]).filter(|v| v.is_finite()) else { continue };
                let mut depth = (stands - r) * out * nr.abs();
                // A rung takes a shell one stepdown thick, and at a shoulder
                // that shell stands across the bar: it is thin along it.
                if by == HeavyPass::Rough && depth > worst.0 {
                    depth = sky.along(s, r, depth);
                }
                if depth > worst.0 {
                    worst = (depth, at);
                }
            }
        }
        for (p, q) in feeds[i..end].iter().flatten() {
            sky.cut((p.0, p.1.abs()), (q.0, q.1.abs()), nose, 0.0);
        }
        i = end + 1;
    }
    let (depth_mm, at) = worst;
    // Each rung of a ladder stops one stepdown in front of the next at a
    // shoulder, and its nose leaves its own radius in that corner: the next
    // rung meets that much more there.
    let corner = if by == HeavyPass::Rough { nose - (nose * nose - limit_mm * limit_mm).max(0.0).sqrt() } else { 0.0 };
    let edge = (tool.kind == ToolKind::Turning && tool.flute_len.is_finite() && tool.flute_len > 0.0).then_some(tool.flute_len);
    match edge {
        Some(e) if depth_mm > e + SOFT => warns.push(Warning::HeavyCut { at, depth_mm, limit_mm: e, by, held: true }),
        _ if depth_mm > limit_mm + corner + SOFT => warns.push(Warning::HeavyCut { at, depth_mm, limit_mm, by, held: false }),
        _ => {}
    }
}
