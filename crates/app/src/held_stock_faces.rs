//! Where steel meets the held stock (#8305): heights over a footprint, and
//! the side faces across a pair of jaws at any angle seen from above.
//! Provenance: plain bisection over the body's own exact ray reads, as
//! `Body::holding_bounds` does it for the axes.

use super::{Held, TOL, What, boxed};
use crate::geometry::{Aabb, Point3, quat_rotate_point};
use crate::schema::Location;
use crate::stock_sim::Body;

/// A closed range along one axis.
pub type Range = (f64, f64);
/// No limit along an axis.
pub const ALL: Range = (f64::NEG_INFINITY, f64::INFINITY);

/// An upright frame seen from above: `along` the jaws (its x axis) and
/// across them (its y axis), from the point `at`.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    at: (f64, f64),
    along: (f64, f64),
}

impl Plan {
    /// The world's own X and Y.
    pub const WORLD: Plan = Plan { at: (0.0, 0.0), along: (1.0, 0.0) };
    /// The world turned a quarter: across it runs along -X.
    const TURNED: Plan = Plan { at: (0.0, 0.0), along: (0.0, 1.0) };

    /// The frame that stands at `pose`; `None` when it is tilted.
    #[must_use]
    pub fn of(pose: &Location) -> Option<Self> {
        let up = quat_rotate_point(pose.rot, Point3::new(0.0, 0.0, 1.0));
        let x = quat_rotate_point(pose.rot, Point3::new(1.0, 0.0, 0.0));
        let long = x.x.hypot(x.y);
        (up.z > 1.0 - 1e-9 && long > 0.5).then(|| Plan { at: (pose.pos.x, pose.pos.y), along: (x.x / long, x.y / long) })
    }

    /// (along, across) of a world point.
    #[must_use]
    pub fn local(&self, x: f64, y: f64) -> (f64, f64) {
        let (dx, dy) = (x - self.at.0, y - self.at.1);
        (dx * self.along.0 + dy * self.along.1, dy * self.along.0 - dx * self.along.1)
    }

    /// The world point of (along, across).
    #[must_use]
    pub fn world(&self, along: f64, across: f64) -> (f64, f64) {
        let (u, v) = self.along;
        (self.at.0 + along * u - across * v, self.at.1 + along * v + across * u)
    }

    /// Do two frames run the same way, or opposite ways?
    #[must_use]
    pub fn parallel_to(&self, other: &Plan) -> bool {
        (self.along.0 * other.along.1 - self.along.1 * other.along.0).abs() < 1e-6
    }
}

/// A footprint: ranges along and across a [`Plan`].
pub type Foot = (Range, Range);

fn holds(r: Range, v: f64, grow: f64) -> bool {
    v >= r.0 - grow && v <= r.1 + grow
}

/// Does material stand at the heights `z`, deeper than a film?
fn stands(spans: &[(f64, f64)], z: Range) -> bool {
    spans.iter().any(|(lo, hi)| hi.min(z.1) - lo.max(z.0) > TOL)
}

impl Held {
    /// The box of all its material.
    ///
    /// # Errors
    /// No material is left, or the exact stock cannot be read.
    pub fn whole(&self) -> Result<Aabb, String> {
        let gone = || format!("'{}' leaves no material", self.from);
        let z = self.heights(&Plan::WORLD, (ALL, ALL)).ok_or_else(gone)?;
        self.section(z)?.map(|(x, y)| boxed(x, y, z)).ok_or_else(gone)
    }

    /// The X and the Y extent of the material at the heights `z`; `None`
    /// when nothing stands there.
    ///
    /// # Errors
    /// The exact stock cannot be read.
    pub fn section(&self, z: Range) -> Result<Option<(Range, Range)>, String> {
        let y = self.faces(&Plan::WORLD, z, ALL)?;
        let x = self.faces(&Plan::TURNED, z, ALL)?.map(|(lo, hi)| (-hi, -lo));
        Ok(x.zip(y))
    }

    /// The lowest and the highest Z of the material over a footprint. One
    /// narrower than the grid reads the columns next to it.
    #[must_use]
    pub fn heights(&self, plan: &Plan, foot: Foot) -> Option<Range> {
        let mut out: Option<Range> = None;
        self.over(plan, foot, |_, _, spans| {
            for &(lo, hi) in spans {
                let o = out.unwrap_or((lo, hi));
                out = Some((o.0.min(lo), o.1.max(hi)));
            }
        });
        out
    }

    /// The lowest Z of each material column over a footprint in X and Y.
    #[must_use]
    pub fn lows(&self, foot: Foot) -> Vec<(f64, f64, f64)> {
        let mut out = Vec::new();
        self.over(&Plan::WORLD, foot, |x, y, spans| {
            if let Some(low) = spans.iter().map(|s| s.0).reduce(f64::min) {
                out.push((x, y, low));
            }
        });
        out
    }

    /// The lowest face of the held piece over a point; `None` beside it. It
    /// reads the exact stock where that is kept, else the column there.
    #[must_use]
    pub(crate) fn bottom_at(&self, x: f64, y: f64) -> Option<f64> {
        let cut = match &self.what {
            What::Block(b) => return (x >= b.min.x && x <= b.max.x && y >= b.min.y && y <= b.max.y).then_some(b.min.z),
            What::Cut(cut) => cut,
        };
        let lowest = |spans: &[(f64, f64)]| spans.iter().filter(|s| s.1 - s.0 > TOL).map(|s| s.0).min_by(f64::total_cmp);
        let d = &cut.body.dex;
        let k = d.col(crate::geo2d::Point2::new(x, y))?;
        // Only what belongs to the held piece: a column of it here or next to here.
        let (i, j) = (k % d.nx, k / d.nx);
        let round = |v: usize, n: usize| v.saturating_sub(1)..(v + 2).min(n);
        let mine: Vec<(f64, f64)> =
            round(j, d.ny).flat_map(|j| round(i, d.nx).map(move |i| j * d.nx + i)).filter_map(|k| cut.columns.get(k)).flatten().copied().collect();
        if cut.body.has_continuous_history()
            && let Ok(mut exact) = cut.body.continuous_spans_at(x, y)
        {
            exact.retain(|e| stands(&mine, *e));
            return lowest(&exact);
        }
        lowest(cut.columns.get(k)?)
    }

    /// The outermost faces across `plan` of the material at the heights
    /// `z`, on the lines within `along`; `None` when nothing stands there.
    ///
    /// # Errors
    /// The exact stock cannot be read.
    pub fn faces(&self, plan: &Plan, z: Range, along: Range) -> Result<Option<Range>, String> {
        let cut = match &self.what {
            What::Block(b) => return Ok(block_faces(b, plan, z, along)),
            What::Cut(cut) => cut,
        };
        let mut centres: Vec<(f64, f64, f64)> = Vec::new();
        self.over(plan, (along, ALL), |x, y, spans| {
            if stands(spans, z) {
                centres.push((x, y, plan.local(x, y).1));
            }
        });
        if centres.is_empty() {
            return Ok(None);
        }
        let mut face = |side: f64| -> Result<f64, String> {
            centres.sort_by(|a, b| (b.2 * side).total_cmp(&(a.2 * side)));
            let ray = Ray { body: &cut.body, plan, side, z };
            let mut best = f64::NEG_INFINITY;
            for &(x, y, across) in &centres {
                if across * side + REACH * cut.body.dex.cell <= best {
                    break;
                }
                best = best.max(ray.face(x, y, across * side, best)?);
            }
            Ok(best * side)
        };
        let (lo, hi) = (face(-1.0)?, face(1.0)?);
        Ok(Some((lo, hi)))
    }

    /// Does the part lie flat at the height `seat` on the footprints
    /// `feet`: is its centre of mass over what touches there?
    #[must_use]
    pub fn steady(&self, seat: f64, feet: &[(Plan, Foot)]) -> bool {
        let What::Cut(cut) = &self.what else { return true };
        let grow = cut.body.dex.cell;
        let (mut mass, mut mx, mut my) = (0.0_f64, 0.0_f64, 0.0_f64);
        let mut touch: Vec<(f64, f64)> = Vec::new();
        self.over(&Plan::WORLD, (ALL, ALL), |x, y, spans| {
            let m: f64 = spans.iter().map(|(lo, hi)| hi - lo).sum();
            mass += m;
            mx += m * x;
            my += m * y;
            let on = |(plan, f): &(Plan, Foot)| {
                let (a, c) = plan.local(x, y);
                holds(f.0, a, grow) && holds(f.1, c, grow)
            };
            if spans.iter().any(|s| (s.0 - seat).abs() <= TOL) && feet.iter().any(on) {
                touch.push((x, y));
            }
        });
        if mass <= 0.0 || touch.is_empty() {
            return false;
        }
        let (cx, cy) = (mx / mass, my / mass);
        // The centre is over the feet when no direction has all feet behind it.
        (0..32).all(|k| {
            let (s, c) = (f64::from(k) * std::f64::consts::PI / 16.0).sin_cos();
            touch.iter().map(|&(x, y)| (x - cx) * c + (y - cy) * s).fold(f64::NEG_INFINITY, f64::max) >= -grow
        })
    }

    /// Visit the material columns whose centre is over a footprint.
    fn over(&self, plan: &Plan, foot: Foot, mut visit: impl FnMut(f64, f64, &[(f64, f64)])) {
        match &self.what {
            What::Block(b) => {
                let c = plan.local(0.5 * (b.min.x + b.max.x), 0.5 * (b.min.y + b.max.y));
                let r = 0.5 * (b.max.x - b.min.x).hypot(b.max.y - b.min.y);
                if holds(foot.0, c.0, r) && holds(foot.1, c.1, r) {
                    visit(0.5 * (b.min.x + b.max.x), 0.5 * (b.min.y + b.max.y), &[(b.min.z, b.max.z)]);
                }
            }
            What::Cut(cut) => {
                let d = &cut.body.dex;
                let grow = |r: Range| if r.1 - r.0 < 2.0 * d.cell { d.cell } else { 0.0 };
                let (ga, gc) = (grow(foot.0), grow(foot.1));
                for (k, spans) in cut.columns.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
                    let p = d.center(k % d.nx, k / d.nx);
                    let (a, c) = plan.local(p.x, p.y);
                    if holds(foot.0, a, ga) && holds(foot.1, c, gc) {
                        visit(p.x, p.y, spans);
                    }
                }
            }
        }
    }
}

/// The faces of an uncut block: its corners across the frame.
fn block_faces(b: &Aabb, plan: &Plan, z: Range, along: Range) -> Option<Range> {
    let at: Vec<(f64, f64)> = [(b.min.x, b.min.y), (b.max.x, b.min.y), (b.max.x, b.max.y), (b.min.x, b.max.y)]
        .iter()
        .map(|&(x, y)| plan.local(x, y))
        .collect();
    let span = |v: &dyn Fn(&(f64, f64)) -> f64| at.iter().map(v).fold((f64::INFINITY, f64::NEG_INFINITY), |o, v| (o.0.min(v), o.1.max(v)));
    let a = span(&|p| p.0);
    (b.max.z.min(z.1) - b.min.z.max(z.0) > TOL && a.1 > along.0 && a.0 < along.1).then(|| span(&|p| p.1))
}

/// How far past a column's centre its side face can be, in cells.
const REACH: f64 = 1.5;

/// The way out of the stock from a column's centre, across a frame.
struct Ray<'a> {
    body: &'a Body,
    plan: &'a Plan,
    /// +1 toward the frame's +y, else -1.
    side: f64,
    z: Range,
}

impl Ray<'_> {
    /// The face past the centre `(x, y)`, whose distance along the ray is
    /// `from`; `best` when it is not further out than that.
    fn face(&self, x: f64, y: f64, from: f64, best: f64) -> Result<f64, String> {
        let cell = self.body.dex.cell;
        if !self.body.has_continuous_history() {
            return Ok(best.max(from + 0.5 * cell));
        }
        let (u, v) = self.plan.along;
        let solid = |t: f64| {
            let s = (t - from) * self.side;
            self.body.continuous_spans_at(x - s * v, y + s * u).map(|s| stands(&s, self.z))
        };
        let mut yes = from;
        if best > from {
            if !solid(best + 1e-6)? {
                return Ok(best);
            }
            yes = best;
        }
        let end = from + REACH * cell;
        let mut no = end;
        while yes < end {
            no = (yes + 0.5 * cell).min(end);
            if !solid(no)? {
                break;
            }
            yes = no;
        }
        for _ in 0..40 {
            if (no - yes).abs() <= 1e-9 {
                break;
            }
            let mid = 0.5 * (yes + no);
            if solid(mid)? {
                yes = mid;
            } else {
                no = mid;
            }
        }
        Ok(best.max(yes))
    }
}
