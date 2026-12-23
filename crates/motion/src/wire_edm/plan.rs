//! Wire EDM pass plan of a tabbed cut with skims (#538 x #539, flow
//! slice 53a): the passes in cut order, so that the tabs hold whatever
//! stays in the machine until its last pass is cut.
//!
//! - A die (the outside stays, the slug falls): the main cut, tabbed;
//!   the tab cut-off, which frees the slug; then each skim as a full,
//!   untabbed lap - the slug is out, nothing is left to hold, and a
//!   skim may walk either way round.
//! - A punch (the inside stays), flow slice 53c: held by ONE tab, its
//!   passes cut back and forth between the tab's two edges, the tab cut
//!   last on the main cut's line (`shuttle`). More tabs, or a skim
//!   stated reversed, are refused there by name.
//! - An open run (left, right, centre) states no slug to hold: tabs with
//!   skims stay refused by name (`skims::check_passes`).
//!
//! A die's path returns to the threading point once per tabbed run and
//! per tab, and once per untabbed lap; [`plan_split`] reads its passes
//! back from that law alone (T + T + S returns). A punch with skims is
//! read from its pass marks (`shuttle::PASS_NOTE`). Where the control
//! stops (slug out, tab cut) is the post's business.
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
use super::{cut_pass, invalid, pass_notes, ring, start_side, WireParams, WireSide, MIN_LEAD};
use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::{Loop, Point2};
use crate::geometry::Point3;
use crate::machining2d::GenError;

/// A closed profile's pass laid out: the profile as given, the wire
/// ring, the threading point, the lead's length, the corner rest, and
/// the ring's segment and point nearest the threading point.
pub(super) struct Laid {
    pub given: Vec<Point2>,
    pub ring: Vec<Point2>,
    pub start: Point2,
    pub lead: f64,
    pub rest: Option<UncutRest>,
    pub seg: usize,
    pub foot: Point2,
}

/// Lay out a closed profile's pass at `p`'s offset (moved out of
/// `cut_pass`, flow slice 53c): the profile, the wire ring, the corner
/// minimum, the start hole and its side - each refused by name.
pub(super) fn lay_out(loops: &[Loop], chains: &[Vec<Point2>], p: &WireParams) -> Result<Laid, GenError> {
    let (given, profile) = ring::profile(loops, chains)?;
    if p.side.is_open_side() {
        return Err(invalid(format!(
            "the side is {} of travel, but the profile is closed - a closed profile states its die or punch side (left / right / centre is an open run's side)",
            p.side.word()
        )));
    }
    let k = p.kerf_offset();
    let path_ring = ring::wire_ring(&profile, p.side, k)?;
    // The corner minimum (#290 D8): every point of the profile must be
    // touched by the kerf - judged before the start hole, so a profile
    // the wire cannot cut is refused whatever else is stated.
    let corner_rest = laws::cover(&given, &path_ring, p)?;
    let Some(start) = p.start else {
        return Err(invalid(format!(
            "no start hole is stated - a closed profile is cut from a threading point ({}); the wire cannot be threaded through solid material",
            match p.side {
                WireSide::Die => "a start hole in the slug, inside the profile",
                WireSide::Punch | WireSide::Left | WireSide::Right | WireSide::Centre => {
                    "a start hole or the stock's edge, outside the profile"
                }
            }
        )));
    };
    let (seg, foot) = ring::nearest(&path_ring, start);
    let lead = ring::dist(start, foot);
    if !(lead.is_finite() && lead > MIN_LEAD) {
        return Err(GenError::invalid_at(
            format!(
                "wire contour: the start hole at X{:.3} Y{:.3} stands on the wire path itself - move it off the profile by more than the kerf offset ({k:.4} mm)",
                start.x, start.y
            ),
            Point3::new(start.x, start.y, p.plane_z),
        ));
    }
    start_side(&profile, &path_ring, start, p)?;
    Ok(Laid { given, ring: path_ring, start, lead, rest: corner_rest, seg, foot })
}

/// Where each pass of a tabbed plan lies in the path's moves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanSplit {
    /// The tab cut-off's moves.
    pub cutoff: Range<usize>,
    /// Each skim's moves, in cut order.
    pub skims: Vec<Range<usize>>,
    /// A punch cut back and forth: the main cut's way, then each skim's
    /// (flow slice 53c-1 review). Empty for a die and a punch without
    /// skims: each of their passes is a full lap from the threading point.
    pub ways: Vec<PassWay>,
    /// A punch cut back and forth from a start hole not beside the tab:
    /// the main cut's run out from the lead's foot to the tab's nearer
    /// edge, which cuts that stretch of profile the other way round
    /// before the main cut's way (flow slice 53c-1 delta read, D1).
    /// `None` when the foot is the edge, for a die, and without skims.
    pub run_out: Option<PassWay>,
}

/// One pass of a punch cut back and forth, as a post needs it: the moves
/// that cut along the profile one way - the main cut's from the end of
/// its run out (back along that kerf and on round to the far edge), a
/// skim's after its connector and before the climb into the tab cut;
/// never the lead or a connector - and the way they turn round the
/// profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassWay {
    /// The profile moves, a sub-range of the pass's own moves.
    pub profile: Range<usize>,
    /// `true` when the pass walks counter-clockwise round the profile.
    pub ccw: bool,
}

/// Read a tabbed plan of `tabs` tabs and `skims` skims on `side` back
/// from its returns to the threading point `start`, or a punch with
/// skims from its pass marks (module head). The main cut is the moves
/// before the first range. Any other count of returns or marks, a path
/// that does not end where its law says, no tabs, or an open run's side
/// reads `None` - regenerate, never guess.
#[must_use]
pub fn plan_split(path: &Toolpath, start: Point2, tabs: usize, skims: usize, side: WireSide) -> Option<PlanSplit> {
    if tabs == 0 {
        return None;
    }
    if side == WireSide::Punch && skims > 0 {
        return super::shuttle::split(path, start, tabs, skims);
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
    // A die, or a punch without skims: T + T + S returns.
    if side.is_open_side() || home.len() != tabs.checked_mul(2)?.checked_add(skims)? {
        return None;
    }
    let first = 2 * tabs;
    let skims = (0..skims).map(|i| span(first + i, first + i + 1)).collect::<Option<Vec<_>>>()?;
    Some(PlanSplit { cutoff: span(tabs, 2 * tabs)?, skims, ways: Vec::new(), run_out: None })
}

/// The passes of a tabbed cut with skims, in cut order (module head).
/// `skims::check_passes` has judged the offsets already.
pub(super) fn tabbed_plan(loops: &[Loop], chains: &[Vec<Point2>], rough: &WireParams, skims: &[WirePass]) -> Result<Toolpath, GenError> {
    let n = skims.len();
    match rough.side {
        WireSide::Die => {
            let mut path = cut_pass(loops, chains, rough, false)?;
            path.notes.push("wire EDM: die - the tab cut-off frees the slug, which is taken out before skim 1; each skim then cuts a full lap, untabbed".into());
            for (i, s) in skims.iter().enumerate() {
                let p = WireParams { tabs: None, ..s.params(rough) };
                let pass = cut_pass(loops, chains, &p, s.reverse).map_err(|e| named(e, i, s))?;
                path.moves.extend(pass.moves);
                let how = if s.reverse { "clockwise (reversed), a full lap" } else { "counter-clockwise, a full lap" };
                say_skim(&mut path, (i, n), s, how, pass.notes);
            }
            Ok(path)
        }
        WireSide::Punch => super::shuttle::punch_shuttle(loops, chains, rough, skims),
        WireSide::Left | WireSide::Right | WireSide::Centre => Err(invalid(format!(
            "tabs are stated with {n} skim pass(es) on a {} cut - skims are planned round the tabs of a die or a punch only (#538 x #539); remove the tabs or the skims",
            rough.side.word()
        ))),
    }
}

/// A skim's refusal, naming the skim.
pub(super) fn named(e: GenError, i: usize, s: &WirePass) -> GenError {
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

/// A tabbed pass's own door: never reversed, never with an overlap.
pub(super) fn tab_door(p: &WireParams, reverse: bool) -> Result<(), GenError> {
    // A tabbed pass walks its tabs in the rough pass's direction; a
    // reversed one is refused by name, never cut half-tabbed.
    if reverse {
        return Err(invalid("a reversed pass is stated with tabs - tabs are cut on the rough pass's walk only (#538 x #539)".into()));
    }
    // #3216: tabs pin the seam - the lead-out must land on the start
    // hole where the tab cut-off meets the main cut, so an overlap past
    // the seam is refused by name.
    if p.overlap > 0.0 {
        return Err(invalid(
            "a closing overlap is stated with tabs - tabs pin the seam the overlap rides past; state the overlap or the tabs, not both (#539)".into(),
        ));
    }
    Ok(())
}

/// A tabbed pass of a closed profile - the main cut, then the tab
/// cut-off - every law judged at `p`'s offset.
pub(super) fn tabbed_pass(l: &Laid, p: &WireParams, t: &TabParams, reverse: bool) -> Result<Toolpath, GenError> {
    tab_door(p, reverse)?;
    let tb = tabs::tabbed(&l.ring, &l.given, l.start, p, t)?;
    let pts: Vec<Point2> = tb.main.into_iter().chain(tb.cutoff).collect();
    lay(l, &pts, p, reverse, tb.notes)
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
    laws::kerf(&path, &l.given, true, k, z)?;
    let mut said = pass_notes(p, l.start, l.lead, reverse);
    if !tab_notes.is_empty() {
        said.splice(1..2, tab_notes);
    }
    said.extend(l.rest.map(|r| laws::sharp_note(r, k)));
    path.notes.extend(said);
    Ok(path)
}
