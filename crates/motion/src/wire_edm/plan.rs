//! Wire EDM pass plan of a tabbed cut with skims (#538 x #539, flow
//! slice 53a): the passes in cut order, so that the tabs hold whatever
//! stays in the machine until its last pass is cut.
//!
//! - A die (the outside stays, the slug falls): the main cut, tabbed;
//!   the tab cut-off, which frees the slug; then each skim as a full,
//!   untabbed lap - the slug is out, nothing is left to hold, and a
//!   skim may walk either way round.
//! - A punch (the inside stays): the main cut, tabbed; each skim walked
//!   round the SAME tabs, every gap a half-width of the tab width's half
//!   plus that skim's own kerf offset, so each skim leaves the bridge
//!   the main cut left; the tab cut-off last, on the main cut's line
//!   (its offset law is `tabs::door`'s). Each tab keeps a witness of the
//!   rough offset less the finishing offset, said in numbers. A skim
//!   walked the other way round is refused by name: its tabs are walked
//!   in the rough pass's direction. Each skim stretch returns along its
//!   own kerf as a cutting move, so the app door refuses a tabbed punch
//!   with skims by name (flow slice 53b) and this plan stays unreachable
//!   for it until back-and-forth passes from tab edge to tab edge are
//!   built (slice 53c).
//! - An open run (left, right, centre) states no slug to hold: tabs with
//!   skims stay refused by name (`skims::check_passes`).
//!
//! The path returns to the threading point once per tabbed run and per
//! tab, and once per untabbed lap; [`plan_split`] reads the passes back
//! from that law alone (die: T + T + S returns, punch: T + S x T + T).
//! Where the control stops (slug out, tab cut) is the post's business.
//! The cut-off of a tabbed cut without skims is read exactly as before
//! (`tabs::cutoff_split`, a wrapper of [`plan_split`]).
//!
//! Provenance: general wire EDM practice as the public literature that
//! umbrella #290 cites describes it - tabs hold the part that stays
//! until a separate cut-off, skims follow at decreasing offsets - read
//! through the owner's provisional answers Q5, Q6, Q7 and Q10 of the
//! flow plan. Our own code; no vendor post, control manual or CAM
//! product behaviour was consulted.

use std::ops::Range;

use super::laws::{self, UncutRest};
use super::skims::{say_skim, WirePass};
use super::tabs::{self, TabParams, HOME_TOL};
use super::{cut_part, invalid, pass_notes, WireParams, WireSide};
use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::{Loop, Point2};
use crate::geometry::Point3;
use crate::machining2d::GenError;

/// Which part of a tabbed pass to cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// The main cut, then the tab cut-off (a tabbed cut without skims;
    /// a die's rough pass).
    All,
    /// The main cut alone, its cut-off said to come last (a punch's
    /// rough pass).
    Main,
    /// The tab cut-off alone (a punch's last section).
    Cutoff,
    /// A skim's runs round the tabs at its own offset (a punch's skim).
    SkimRuns,
}

/// A closed profile's pass laid out: the profile as given, the wire
/// ring, the threading point, the lead's length and the corner rest.
pub(super) struct Laid<'a> {
    pub given: &'a [Point2],
    pub ring: &'a [Point2],
    pub start: Point2,
    pub lead: f64,
    pub rest: Option<UncutRest>,
}

/// Where each pass of a tabbed plan lies in the path's moves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanSplit {
    /// The tab cut-off's moves.
    pub cutoff: Range<usize>,
    /// Each skim's moves, in cut order.
    pub skims: Vec<Range<usize>>,
}

/// Read a tabbed plan of `tabs` tabs and `skims` skims on `side` back
/// from its returns to the threading point `start` (module head). The
/// main cut is the moves before the first range. Any other count of
/// returns, a path that does not end at `start`, no tabs, or an open
/// run's side reads `None` - regenerate, never guess.
#[must_use]
pub fn plan_split(path: &Toolpath, start: Point2, tabs: usize, skims: usize, side: WireSide) -> Option<PlanSplit> {
    if tabs == 0 {
        return None;
    }
    let home: Vec<usize> = path
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| (m.to.x - start.x).hypot(m.to.y - start.y) <= HOME_TOL)
        .map(|(i, _)| i)
        .collect();
    let last = path.moves.len().checked_sub(1)?;
    if home.last() != Some(&last) {
        return None;
    }
    // The first move after the `j`-th return (counted from 1).
    let after = |j: usize| home.get(j.checked_sub(1)?).map(|i| i + 1);
    let span = |a: usize, b: usize| Some(after(a)?..after(b)?);
    let (want, cutoff, first_skim) = match side {
        WireSide::Die => (tabs.checked_mul(2)?.checked_add(skims)?, (tabs, 2 * tabs), 2 * tabs),
        WireSide::Punch => {
            let n = tabs.checked_mul(skims.checked_add(2)?)?;
            (n, (n - tabs, n), tabs)
        }
        WireSide::Left | WireSide::Right | WireSide::Centre => return None,
    };
    if home.len() != want {
        return None;
    }
    let per = if side == WireSide::Die { 1 } else { tabs };
    let skims = (0..skims).map(|i| span(first_skim + i * per, first_skim + (i + 1) * per)).collect::<Option<Vec<_>>>()?;
    Some(PlanSplit { cutoff: span(cutoff.0, cutoff.1)?, skims })
}

/// The passes of a tabbed cut with skims, in cut order (module head).
/// `skims::check_passes` has judged the offsets already.
pub(super) fn tabbed_plan(loops: &[Loop], chains: &[Vec<Point2>], rough: &WireParams, skims: &[WirePass]) -> Result<Toolpath, GenError> {
    let n = skims.len();
    match rough.side {
        WireSide::Die => {
            let mut path = cut_part(loops, chains, rough, false, Part::All)?;
            path.notes.push("wire EDM: die - the tab cut-off frees the slug, which is taken out before skim 1; each skim then cuts a full lap, untabbed".into());
            for (i, s) in skims.iter().enumerate() {
                let p = WireParams { tabs: None, ..s.params(rough) };
                let pass = cut_part(loops, chains, &p, s.reverse, Part::All).map_err(|e| named(e, i, s))?;
                path.moves.extend(pass.moves);
                let how = if s.reverse { "clockwise (reversed), a full lap" } else { "counter-clockwise, a full lap" };
                say_skim(&mut path, (i, n), s, how, pass.notes);
            }
            Ok(path)
        }
        WireSide::Punch => {
            if let Some((i, s)) = skims.iter().enumerate().find(|(_, s)| s.reverse) {
                return Err(invalid(format!(
                    "skim {} (condition {}) is stated reversed on a tabbed punch - a tabbed punch cuts every skim in the main cut's direction and returns along its kerf; back-and-forth passes from tab edge to tab edge are not built yet; walk that skim counter-clockwise or remove the tabs",
                    i + 1,
                    s.condition
                )));
            }
            let mut path = cut_part(loops, chains, rough, false, Part::Main)?;
            for (i, s) in skims.iter().enumerate() {
                let pass = cut_part(loops, chains, &s.params(rough), false, Part::SkimRuns).map_err(|e| named(e, i, s))?;
                path.moves.extend(pass.moves);
                say_skim(&mut path, (i, n), s, "counter-clockwise round the tabs (each gap the tab width plus this skim's kerf width)", pass.notes);
            }
            let cut = cut_part(loops, chains, rough, false, Part::Cutoff)?;
            path.moves.extend(cut.moves);
            let (k, finish) = (rough.kerf_offset(), skims.last().map_or(rough.kerf_offset(), |s| s.params(rough).kerf_offset()));
            let id = rough.tabs.as_ref().and_then(|t| t.cutoff.as_ref()).map_or("", |c| c.0.as_str());
            path.notes.push(format!(
                "wire EDM: the tab cut-off comes last, after skim {n}, with condition {id} on the rough pass's line ({k:.4} mm from the profile) - it frees the punch; each tab keeps a witness {:.4} mm proud of the finished profile ({finish:.4} mm)",
                k - finish
            ));
            Ok(path)
        }
        WireSide::Left | WireSide::Right | WireSide::Centre => Err(invalid(format!(
            "tabs are stated with {n} skim pass(es) on a {} cut - skims are planned round the tabs of a die or a punch only (#538 x #539); remove the tabs or the skims",
            rough.side.word()
        ))),
    }
}

/// A skim's refusal, naming the skim.
fn named(e: GenError, i: usize, s: &WirePass) -> GenError {
    let say = |m: String| {
        let why = m.strip_prefix("wire contour: ").unwrap_or(&m);
        format!("wire contour: skim {} (condition {}) - {why}", i + 1, s.condition)
    };
    match e {
        GenError::Invalid(m) => GenError::Invalid(say(m)),
        GenError::At { msg, at } => GenError::At { msg: say(msg), at },
        e => e,
    }
}

/// A tabbed pass of a closed profile: `part` of it, every law judged at
/// `p`'s offset.
pub(super) fn tabbed_pass(l: &Laid, p: &WireParams, t: &TabParams, reverse: bool, part: Part) -> Result<Toolpath, GenError> {
    // A tabbed pass walks its tabs in the rough pass's direction; a
    // reversed one is refused by name, never cut half-tabbed.
    if reverse {
        return Err(invalid("a reversed pass is stated with tabs - a tabbed pass is cut in the main cut's direction and returns along its kerf; back-and-forth passes from tab edge to tab edge are not built yet (#538 x #539)".into()));
    }
    // #3216: tabs pin the seam - the lead-out must land on the start
    // hole where the tab cut-off meets the main cut, so an overlap past
    // the seam is refused by name.
    if p.overlap > 0.0 {
        return Err(invalid(
            "a closing overlap is stated with tabs - tabs pin the seam the overlap rides past; state the overlap or the tabs, not both (#539)".into(),
        ));
    }
    let (pts, notes) = match part {
        Part::All => {
            let tb = tabs::tabbed(l.ring, l.given, l.start, p, t)?;
            (tb.main.into_iter().chain(tb.cutoff).collect(), tb.notes)
        }
        Part::Main => {
            let mut tb = tabs::tabbed(l.ring, l.given, l.start, p, t)?;
            tb.notes.truncate(1);
            tb.notes.push("wire EDM: the tab cut-off is cut last, after the skims - the tabs hold the punch through every skim".into());
            (tb.main, tb.notes)
        }
        Part::Cutoff => (tabs::tabbed(l.ring, l.given, l.start, p, t)?.cutoff, Vec::new()),
        Part::SkimRuns => (tabs::tabbed_runs(l.ring, l.given, l.start, p, t)?, Vec::new()),
    };
    lay(l, &pts, p, reverse, notes)
}

/// Lay `pts` after the threading point as feed moves, judge the kerf
/// law at `p`'s offset and say the pass; `tab_notes` replace the lead's
/// note of a tabbed pass.
pub(super) fn lay(l: &Laid, pts: &[Point2], p: &WireParams, reverse: bool, tab_notes: Vec<String>) -> Result<Toolpath, GenError> {
    let z = p.plane_z;
    let mut b = PathBuilder::new(Point3::new(l.start.x, l.start.y, z));
    for q in pts {
        b.push(MoveKind::Feed, Point3::new(q.x, q.y, z), None);
    }
    let mut path = b.finish();
    if path.moves.len() < 4 {
        return Err(invalid("the wire path lays down no cut".into()));
    }
    // The certificate: no move brings the kerf into the product.
    let k = p.kerf_offset();
    laws::kerf(&path, l.given, true, k, z)?;
    let mut said = pass_notes(p, l.start, l.lead, reverse);
    if !tab_notes.is_empty() {
        said.splice(1..2, tab_notes);
    }
    said.extend(l.rest.map(|r| laws::sharp_note(r, k)));
    path.notes.extend(said);
    Ok(path)
}
