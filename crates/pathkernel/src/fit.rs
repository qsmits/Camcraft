//! Implements the fit stage (stage 8) of the path kernel (#4895 step a7, design `docs/design/path-kernel-k0-rev3.md` 4.6; `docs/decisions/4895-a7-fit-round-runs.md`): a proved run of chords that lies along circular arcs becomes G2/G3 arcs within the fit tolerance of 0.005, with tangent joints where the run is smooth, or it is refused by name (circular interpolation of RS-274 / ISO 6983; arc fitting of a polyline as in Meek and Walton 1995, design section 12).
//!
//! - The input is one round run: the points of a curve that the stage which
//!   made it proved round (a lead arc, an S-lead, the lead out, the closing
//!   lap of a round wall), each point with its depth. The stage keeps no
//!   chord: each chord of the run is inside one arc, or the run is refused.
//! - Each arc goes through points of the run (its circle is the circle
//!   through the first, middle and last points of its part). Its bound to
//!   the proved chords is exact ([`arc`]): never farther than [`FIT_TOL`].
//! - The arcs are greedy: each one as long as the bound, the forward order of
//!   the points and the sweep cap [`MAX_ARC_SWEEP`] allow (a doubling, then a
//!   halving search over the point count).
//! - At a joint where the run turns by less than [`JOINT_BREAK`] (it is
//!   smooth there), the two arcs must meet within [`JOINT_BREAK`].

mod arc;

pub use arc::FitArc;

use crate::verdict::{Refusal, Stage, Verdict};
use crate::{KERNEL_TOL, Point2, finite};
use arc::Try;

/// The fit tolerance (mm): design 4.6 ("the fit tolerance 0.005") and #7438.
pub const FIT_TOL: f64 = 0.005;
/// The largest sweep (rad) of one arc: a half turn. Waits for the maintainer
/// (`docs/decisions/4895-a7-fit-round-runs.md`, number 1).
pub const MAX_ARC_SWEEP: f64 = std::f64::consts::PI;
/// The arc count bound of one run (4.6, "with the arc count bound"). Waits
/// for the maintainer (`docs/decisions/4895-a7-fit-round-runs.md`, number 2).
pub const MAX_FIT_ARCS: usize = 1024;
/// The tangent break (rad) of a smooth joint: 1 deg (design 4.6 and 6).
pub const JOINT_BREAK: f64 = std::f64::consts::PI / 180.0;
/// The largest coordinate and depth of an input, and of an arc centre.
pub const MAX_FIT_COORD: f64 = 1e12;

/// Refusal reason: a curve does not fit within the tolerance with the arc count bound (4.6).
pub const FIT_NOT_REACHED: &str = "a curve does not fit within 0.005 mm as at most 1024 tangent arcs of at most a half turn";
/// Refusal reason: a round wall would get line moves (4.6).
pub const FIT_CHORD: &str = "a round wall would get line moves: a chord of the round run lies on no arc";
/// Refusal reason: an input of the fit that is not valid.
pub const BAD_FIT_INPUT: &str =
    "the fit reads at least two points with finite coordinates and depths of at most 1e12 in size, and no two neighbour points the same";

const FIX_TOL: &str = "sample the round curve finer, so that each chord is within 0.005 mm of its arc";
const FIX_COUNT: &str = "the curve needs more arcs than the bound: split the curve, or ask for a larger arc count bound";
const FIX_JOINT: &str = "the arcs of a smooth curve would meet at a corner: sample the curve finer";
const FIX_CHORD: &str = "a straight part is not a round run: give it to the fit as lines";

fn refuse(reason: &'static str, at: Point2, fix: &'static str) -> Refusal {
    Refusal::new(Stage::Fit, reason).at(at).fix(fix)
}

fn check_input(pts: &[(Point2, f64)]) -> Result<(), Refusal> {
    let bad = || Refusal::new(Stage::Fit, BAD_FIT_INPUT);
    if pts.len() < 2 {
        return Err(bad());
    }
    for (p, z) in pts {
        if !finite(&[p.x, p.y, *z]) || p.x.abs() > MAX_FIT_COORD || p.y.abs() > MAX_FIT_COORD || z.abs() > MAX_FIT_COORD {
            return Err(bad());
        }
    }
    match pts.windows(2).find(|w| (w[1].0.x - w[0].0.x).hypot(w[1].0.y - w[0].0.y) <= KERNEL_TOL) {
        Some(w) => Err(bad().at(w[0].0)),
        None => Ok(()),
    }
}

/// The angle (rad, 0 to pi) between the directions `u` and `v`.
fn angle(u: Point2, v: Point2) -> f64 {
    (u.x * v.y - u.y * v.x).atan2(u.x * v.x + u.y * v.y).abs()
}

fn sub(a: Point2, b: Point2) -> Point2 {
    Point2::new(a.x - b.x, a.y - b.y)
}

/// The longest run from `i` that fits as one arc: the last index and its arc.
fn longest(pts: &[(Point2, f64)], i: usize) -> Result<(usize, FitArc), Refusal> {
    let last = pts.len().saturating_sub(1);
    if last < i.saturating_add(2) {
        return Err(refuse(FIT_CHORD, pts[i.min(last)].0, FIX_CHORD));
    }
    let fits = |j: usize| match arc::try_run(&pts[i..=j]) {
        Try::Fits(a) => Some(a),
        _ => None,
    };
    // Doubling: the counts 3, 5, 9, 17, ... until one fits and a larger one
    // does not. Three points in one line (two chords on one wall) do not stop
    // the search: a longer part of the run can still lie on one circle.
    let first = arc::try_run(&pts[i..=i + 2]);
    let mut good = match first {
        Try::Fits(a) => Some((i + 2, a)),
        _ => None,
    };
    let mut bad = None;
    let (mut at, mut step) = (i + 2, 4_usize);
    while at < last {
        at = i.saturating_add(step).min(last);
        match fits(at) {
            Some(a) => good = Some((at, a)),
            None if good.is_some() => {
                bad = Some(at);
                break;
            }
            None => {}
        }
        step = step.saturating_mul(2);
    }
    let Some(mut good) = good else {
        return Err(match first {
            Try::Straight => refuse(FIT_CHORD, pts[i].0, FIX_CHORD),
            _ => refuse(FIT_NOT_REACHED, pts[i].0, FIX_TOL),
        });
    };
    // Halving between the last count that fits and the first that does not.
    if let Some(mut hi) = bad {
        while hi - good.0 > 1 {
            let mid = good.0 + (hi - good.0) / 2;
            match fits(mid) {
                Some(a) => good = (mid, a),
                None => hi = mid,
            }
        }
    }
    // One chord left after this arc: the last arc needs three points.
    if last - good.0 == 1 {
        let j = good.0 - 1;
        match (j >= i + 2).then(|| fits(j)).flatten() {
            Some(a) => good = (j, a),
            None => return Err(refuse(FIT_CHORD, pts[good.0].0, FIX_CHORD)),
        }
    }
    Ok(good)
}

/// True when the arcs `prev` and `next` may meet at the point `k` of the run:
/// where the run is smooth there (it turns by less than [`JOINT_BREAK`]),
/// they break by less than [`JOINT_BREAK`].
fn joint_ok(pts: &[(Point2, f64)], k: usize, prev: &FitArc, next: &FitArc) -> bool {
    let turn = angle(sub(pts[k].0, pts[k - 1].0), sub(pts[k + 1].0, pts[k].0));
    turn >= JOINT_BREAK || angle(prev.tangent(1.0), next.tangent(0.0)) < JOINT_BREAK
}

/// The fit stage on one round run: its points (each with its depth) in the
/// order of motion. The arcs from the first point to the last, each joint at
/// a point of the run; or the refusal by name.
///
/// When the next arc would meet the arc before it at a corner of a smooth
/// run, the arc before ends one point earlier, then one more, while it keeps
/// three points (an arc that runs on past the end of its circle, as across
/// the turn of an S-lead, meets the next one tangent only at that end).
pub fn fit_round(pts: &[(Point2, f64)]) -> Result<Verdict<Vec<FitArc>>, Refusal> {
    check_input(pts)?;
    let mut arcs: Vec<FitArc> = Vec::new();
    let mut starts: Vec<usize> = Vec::new();
    let mut i = 0_usize;
    while i < pts.len() - 1 {
        if arcs.len() >= MAX_FIT_ARCS {
            return Err(refuse(FIT_NOT_REACHED, pts[i].0, FIX_COUNT));
        }
        let (mut j, mut a) = longest(pts, i)?;
        if let (Some(prev), Some(&s)) = (arcs.last().copied(), starts.last())
            && !joint_ok(pts, i, &prev, &a)
        {
            let mut found = None;
            for k in (s + 2..i).rev() {
                let Try::Fits(p) = arc::try_run(&pts[s..=k]) else { continue };
                let Ok((j2, a2)) = longest(pts, k) else { continue };
                // The shorter arc `p` has another tangent at `s` than the arc that was pushed there:
                // its joint with the arc before it is checked again (review of #7582).
                let before_ok = arcs.len() < 2 || joint_ok(pts, s, &arcs[arcs.len() - 2], &p);
                if before_ok && joint_ok(pts, k, &p, &a2) {
                    found = Some((k, p, j2, a2));
                    break;
                }
            }
            let Some((k, p, j2, a2)) = found else { return Err(refuse(FIT_NOT_REACHED, pts[i].0, FIX_JOINT)) };
            if let Some(last) = arcs.last_mut() {
                *last = p;
            }
            (i, j, a) = (k, j2, a2);
        }
        arcs.push(a);
        starts.push(i);
        i = j;
    }
    Ok(Verdict::done(arcs))
}
