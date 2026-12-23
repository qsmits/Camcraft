//! The pass marks of a punch cut back and forth (#538 x #539, flow
//! slice 53c-1 and its review): one fixed-prefix note on the path, so
//! the post and the simulation read the passes without a schema change.
//!
//! The note: [`PASS_NOTE`], then the first move of each skim and of the
//! tab cut - "58 (skim 1), 64 (skim 2), 71 (the tab cut)" - then, since
//! the review, [`WAY_SEP`] and each pass's way: "the main cut's run out
//! counter-clockwise over moves 1 to 8, the main cut clockwise over
//! moves 9 to 57, skim 1 counter-clockwise over moves 59 to 63, skim 2
//! clockwise over moves 65 to 69" (0-based, both ends counted): the
//! moves that cut along the profile one way, and the way they turn. A
//! post that offsets in the control needs both (the side swaps at each
//! way). The main cut's run out - from the lead's foot to the tab's
//! nearer edge when the start hole is not beside the tab - cuts profile
//! too, the other way round; the main cut's way then starts back along
//! its kerf. The lead, the connectors and the climb into the tab cut
//! are in no way. A note without the ways (slice 53c-1 before the
//! review), or whose main cut does not state every move from the lead's
//! foot on, still reads its marks, but [`split`] reads `None` for it:
//! regenerate, never guess.
//!
//! Provenance: plain text over the path's own move numbers. Our own
//! code.

use std::ops::Range;

use super::super::plan::{PassWay, PlanSplit};
use super::super::tabs::HOME_TOL;
use crate::cl::Toolpath;
use crate::geo2d::Point2;

/// How the note of the pass marks starts (module head).
pub const PASS_NOTE: &str = "wire EDM: back and forth from one tab - passes begin at move ";

/// Where the passes' ways begin in the note (module head).
pub(crate) const WAY_SEP: &str = "; one way: ";

/// How the main cut's run out is named in the note (module head).
const RUN_OUT: &str = "the main cut's run out";

fn turn_word(ccw: bool) -> &'static str {
    if ccw {
        "counter-clockwise"
    } else {
        "clockwise"
    }
}

fn label(j: usize) -> String {
    if j == 0 {
        "the main cut".to_owned()
    } else {
        format!("skim {j}")
    }
}

fn say_way(who: &str, w: &PassWay) -> String {
    format!("{who} {} over moves {} to {}", turn_word(w.ccw), w.profile.start, w.profile.end.saturating_sub(1))
}

/// The note of `marks` (each skim's and the tab cut's first move), the
/// main cut's `run_out` if it has one, and `ways` (the main cut's, then
/// each skim's).
pub(crate) fn note(marks: &[usize], run_out: Option<&PassWay>, ways: &[PassWay]) -> String {
    let n = marks.len();
    let at: Vec<String> = marks.iter().enumerate().map(|(j, m)| if j + 1 == n { format!("{m} (the tab cut)") } else { format!("{m} (skim {})", j + 1) }).collect();
    let way: Vec<String> = run_out.map(|w| say_way(RUN_OUT, w)).into_iter().chain(ways.iter().enumerate().map(|(j, w)| say_way(&label(j), w))).collect();
    format!("{PASS_NOTE}{}{WAY_SEP}{}", at.join(", "), way.join(", "))
}

/// The body of the one [`PASS_NOTE`] on `path`: `None` for no note or two.
fn body(path: &Toolpath) -> Option<&str> {
    let mut found = path.notes.iter().filter_map(|n| n.strip_prefix(PASS_NOTE));
    let body = found.next()?;
    if found.next().is_some() {
        return None;
    }
    Some(body)
}

fn number(s: &str) -> Option<usize> {
    if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// The pass marks: the numbers of the one [`PASS_NOTE`] on `path`, each
/// labelled in order (skim 1, skim 2, ..., the tab cut), with or without
/// the ways after them. No note, two notes, or any label or number out
/// of that form reads `None`.
#[must_use]
pub(crate) fn marks(path: &Toolpath) -> Option<Vec<usize>> {
    let at = body(path)?.split(WAY_SEP).next()?;
    let parts: Vec<&str> = at.split(", ").collect();
    let n = parts.len();
    parts
        .iter()
        .enumerate()
        .map(|(j, part)| {
            let (num, label) = part.split_once(' ')?;
            let want = if j + 1 == n { "(the tab cut)".to_owned() } else { format!("(skim {})", j + 1) };
            if label != want {
                return None;
            }
            number(num)
        })
        .collect()
}

/// One way after its name: "clockwise over moves 9 to 57".
fn read_way(rest: &str) -> Option<PassWay> {
    let rest = rest.strip_prefix(' ')?;
    let (ccw, rest) = if let Some(r) = rest.strip_prefix("counter-clockwise over moves ") {
        (true, r)
    } else {
        (false, rest.strip_prefix("clockwise over moves ")?)
    };
    let (a, b) = rest.split_once(" to ")?;
    let (a, b) = (number(a)?, number(b)?);
    if a > b {
        return None;
    }
    Some(PassWay { profile: a..b.checked_add(1)?, ccw })
}

/// The main cut's run out, if the note states one, and the passes' ways
/// of the one [`PASS_NOTE`] on `path` (module head): `None` for a note
/// without them, or any way out of form.
#[must_use]
pub(crate) fn ways(path: &Toolpath) -> Option<(Option<PassWay>, Vec<PassWay>)> {
    let (_, way) = body(path)?.split_once(WAY_SEP)?;
    let mut parts = way.split(", ").peekable();
    let run_out = match parts.peek().and_then(|p| p.strip_prefix(RUN_OUT)) {
        Some(rest) => {
            let w = read_way(rest)?;
            parts.next();
            Some(w)
        }
        None => None,
    };
    let ways = parts.enumerate().map(|(j, part)| read_way(part.strip_prefix(&label(j))?)).collect::<Option<Vec<_>>>()?;
    Some((run_out, ways))
}

/// The pass ranges' law: the main cut states every move from the lead's
/// foot on - its run out (the other way round, from move 1) and then its
/// way, or its way from move 1; each skim's way inside its own pass,
/// past its connector, the last skim's ending before its climb into the
/// tab cut; the ways alternate.
fn ways_fit(run_out: Option<&PassWay>, ways: &[PassWay], passes: &[Range<usize>]) -> bool {
    let n = passes.len();
    let Some(main) = ways.first() else { return false };
    let main_from = match run_out {
        Some(r) => r.profile.start == 1 && r.profile.start < r.profile.end && r.profile.end == main.profile.start && r.ccw != main.ccw,
        None => main.profile.start == 1,
    };
    main_from
        && ways.len() == n
        && ways.windows(2).all(|w| w[0].ccw != w[1].ccw)
        && ways.iter().zip(passes).enumerate().all(|(j, (w, r))| {
            let p = &w.profile;
            let start_ok = if j == 0 { p.start >= 1 } else { p.start == r.start || p.start == r.start + 1 };
            let end_ok = if j + 1 == n { p.end + 1 == r.end || p.end == r.end } else { p.end == r.end };
            p.start < p.end && p.start >= r.start && start_ok && end_ok
        })
}

/// [`super::super::plan_split`] of a punch with `skims` skims: one tab;
/// exactly `skims + 1` marks, strictly increasing, the first past the
/// main cut's lead, the last on the path's last move (the tab cut is one
/// move); the ways in form and in their passes (`ways_fit`); no move
/// after the lead returns to the threading point.
pub(crate) fn split(path: &Toolpath, start: Point2, tabs: usize, skims: usize) -> Option<PlanSplit> {
    if tabs != 1 {
        return None;
    }
    let m = marks(path)?;
    let last = path.moves.len().checked_sub(1)?;
    if m.len() != skims.checked_add(1)? || *m.first()? == 0 || *m.last()? != last || m.windows(2).any(|w| w[0] >= w[1]) {
        return None;
    }
    if path.moves.iter().skip(1).any(|v| (v.to.x - start.x).hypot(v.to.y - start.y) <= HOME_TOL) {
        return None;
    }
    let passes: Vec<Range<usize>> = std::iter::once(0..m[0]).chain(m.windows(2).map(|w| w[0]..w[1])).collect();
    let (run_out, ways) = ways(path)?;
    if !ways_fit(run_out.as_ref(), &ways, &passes) {
        return None;
    }
    Some(PlanSplit { cutoff: last..path.moves.len(), skims: passes.into_iter().skip(1).collect(), ways, run_out })
}
