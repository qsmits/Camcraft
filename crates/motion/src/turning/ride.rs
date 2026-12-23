//! One nose ride along the bar (#8351): in, along the offset the way the
//! insert cuts, and out. Split from `prof` - the profile, contour and
//! multi-pass kinds chain these rides onto one path.
//!
//! Provenance: a lathe pass that enters in front of the free end, cuts
//! toward the chuck and leaves radially - machine-tool handbook practice;
//! the clearance tests are our own, on this crate's nose offset. No vendor
//! material consulted.

use crate::cl::{MoveKind, PathBuilder};
use crate::machining2d::GenError;

use super::direction::{self, Way};
use super::offset;
use super::profile;
use super::stock::StockEnv;

/// How a ride leaves its cut at the end of the window (#229).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Exit {
    /// Nothing stands past the pass end: a rapid out to the clear radius.
    Rapid,
    /// The bar runs on past the pass end, so the move out cuts through
    /// its uncut end: at the plunge feed, the ride's radial lead.
    Feed,
}

impl Exit {
    /// The exit for a ride over the window `win` inside `stock`: at the
    /// window's top toward the free end, at its bottom toward the chuck.
    pub(crate) fn inside(stock: Option<StockEnv>, win: (f64, f64), way: Way) -> Exit {
        let on = match way {
            Way::FreeEnd { .. } => StockEnv::runs_past(stock, win.1),
            Way::Chuck { .. } => StockEnv::runs_below(stock, win.0),
        };
        if on {
            Exit::Feed
        } else {
            Exit::Rapid
        }
    }
}

/// The air in front of the free end that a ride toward the chuck enters
/// from: how far the nose's edge stands before the bar (mm).
const FRONT_GAP: f64 = 1.0;

/// What every ride of one operation shares: its frame, the clear radius
/// of its rapids, its feeds, how it leaves the cut, and its way (#8351).
/// `pub(crate)` from M5.2 E: the contour kinds chain the same rides.
pub(crate) struct Rail<'a> {
    pub f: &'a profile::Frame,
    /// The silhouette the rides stand on.
    pub pts: &'a [(f64, f64)],
    pub win: (f64, f64),
    pub rho_clear: f64,
    pub feed: f64,
    pub plunge_feed: f64,
    pub nose: f64,
    pub tol: f64,
    pub way: Way,
    pub stock: Option<StockEnv>,
}

/// The station in front of the free end a nose centre stands at with its
/// edge [`FRONT_GAP`] clear of the part and of the bar.
pub(crate) fn front(part_top: f64, bar_top: Option<f64>, nose: f64) -> f64 {
    bar_top.filter(|s| s.is_finite()).map_or(part_top, |s| s.max(part_top)) + nose + FRONT_GAP
}

impl Rail<'_> {
    /// One ride along `cl` (ascending stations), at the distance `d` from
    /// the part.
    ///
    /// Toward the free end: plunge in radially at the window's bottom,
    /// ride up, slide off radially at the top. Toward the chuck: rapid in
    /// front of the free end, in to the ride's radius there - in air - and
    /// feed down the bar to the window's bottom, then off radially. A
    /// window that opens behind the free end is entered the same way,
    /// along the bar at the ride's own distance from the part - where a
    /// larger part stands in that way the ride is refused. A tip with both
    /// contacts plunges in at that window's top instead: only its trailing
    /// side may cut the wall that a plunge leaves behind. Off the cut
    /// at rapid, or at the plunge feed where the bar runs on ([`Exit`]).
    pub(crate) fn ride(&self, b: &mut PathBuilder, cl: &[(f64, f64)], d: f64) -> Result<(), GenError> {
        let (Some(&lo), Some(&hi)) = (cl.first(), cl.last()) else {
            return Err(GenError::Empty("the turning ride holds no point".into()));
        };
        let at = |q: &(f64, f64)| self.f.point(q.1, q.0);
        let clear = |s: f64| self.f.point(self.rho_clear, s);
        let end = match self.way {
            Way::FreeEnd { .. } => {
                b.push(MoveKind::Rapid, clear(lo.0), None);
                b.push(MoveKind::Feed, at(&lo), Some(self.plunge_feed));
                for q in &cl[1..] {
                    b.push(MoveKind::Feed, at(q), Some(self.feed));
                }
                hi.0
            }
            Way::Chuck { both } => {
                let part_top = self.pts.last().map_or(hi.0, |q| q.0);
                let ahead = if part_top > hi.0 {
                    offset::profile_offset(self.pts, d, self.tol * 0.25, hi.0, part_top)?.iter().map(|q| q.1).fold(0.0f64, f64::max)
                } else {
                    0.0
                };
                if both && part_top > hi.0 + self.tol {
                    b.push(MoveKind::Rapid, clear(hi.0), None);
                    b.push(MoveKind::Feed, at(&hi), Some(self.plunge_feed));
                } else if ahead <= hi.1 + self.tol {
                    let front = front(part_top, self.stock.map(|e| e.s_top), self.nose);
                    b.push(MoveKind::Rapid, clear(front), None);
                    b.push(MoveKind::Rapid, self.f.point(hi.1, front), None);
                    b.push(MoveKind::Feed, at(&hi), Some(self.feed));
                } else {
                    return Err(GenError::Invalid(format!(
                        "the part stands {:.3} mm larger in radius between the free end and the top of the cut at Z {:.3}, so a tool that cuts toward the chuck cannot reach the cut from the free end - raise the top height past that shoulder, or use a neutral tool (orientation 6)",
                        ahead - hi.1,
                        self.f.height_of(hi.0)
                    )));
                }
                for q in cl.iter().rev().skip(1) {
                    b.push(MoveKind::Feed, at(q), Some(self.feed));
                }
                lo.0
            }
        };
        match Exit::inside(self.stock, self.win, self.way) {
            Exit::Rapid => b.push(MoveKind::Rapid, clear(end), None),
            Exit::Feed => b.push(MoveKind::Feed, clear(end), Some(self.plunge_feed)),
        }
        Ok(())
    }

    /// Refuse a profile that falls away behind the edge of an insert that
    /// has no contact there. Read on the ride nearest the part, `cl`.
    pub(crate) fn no_fall(&self, cl: &[(f64, f64)]) -> Result<(), GenError> {
        let deep = match self.way {
            Way::Chuck { both: true } | Way::FreeEnd { both: true } => 0.0,
            Way::Chuck { both: false } => direction::fall(cl.iter().rev().map(|q| q.1), false),
            Way::FreeEnd { both: false } => direction::fall(cl.iter().map(|q| q.1), false),
        };
        if deep <= direction::fall_allowed(self.tol) {
            return Ok(());
        }
        let (toward, other) = match self.way {
            Way::Chuck { .. } => ("the chuck", "1"),
            Way::FreeEnd { .. } => ("the free end", "2"),
        };
        Err(GenError::Invalid(format!(
            "the profile gets {deep:.3} mm smaller in radius toward {toward}, and this tool cuts toward {toward}: its trailing flank would cut that wall - \
             end the cut before it, or use a tool that cuts the other way (orientation {other}) or a neutral one (orientation 6)"
        )))
    }
}
