//! The hold law of a tabbed die with skims (#538 with #539): the hold is judged
//! on the path before the skims, as for the same cut without them; each skim is
//! judged at its own kerf; a path that does not hold the stated passes is
//! refused, never judged at a guess.
//! Provenance: our own fixtures (the square of `hold_tests`).

use super::hold_tests::{square, tabbed, walk, K};
use super::*;

const KS: f64 = 0.15;
const HS: f64 = 5.0 - KS;
const START: Point2 = Point2 { x: 0.0, y: 0.0 };

fn job(pts: &[(f64, f64)], cutoff: usize, side: CutSide, skims: &[f64], stock: f64) -> WireVerdict {
    let sections = [0.001, 6.0].iter().map(|&z| WireSection { z, part: square(5.0), stock: Some(square(stock)) }).collect();
    judge(&WireJob {
        path: &walk(START, pts),
        kerf_offset: K,
        skim_offsets: skims.to_vec(),
        side,
        start: Some(START),
        sections,
        cutoff_from: Some(cutoff),
        capture: false,
        taper: false,
        burnout: false,
        verify_tol: 0.0,
        taper_chord: false,
    })
}

/// The tabbed die of `hold_tests` with `laps` skim laps after it.
fn path(laps: usize) -> (Vec<(f64, f64)>, usize) {
    let (mut pts, m) = tabbed();
    for _ in 0..laps {
        pts.extend([(-HS, 0.0), (-HS, -HS), (HS, -HS), (HS, HS), (-HS, HS), (-HS, 0.0), (0.0, 0.0)]);
    }
    (pts, m)
}

#[test]
fn a_die_holds_its_slug_until_the_cut_off_and_skims_after_it() {
    let (pts, m) = path(2);
    let v = job(&pts, m, CutSide::Die, &[KS, KS], 15.0);
    assert!(v.findings.is_empty() && v.held && !v.captured, "{v:?}");
    assert_eq!(v.slugs.len(), 1, "the cut-off frees the slug: {:?}", v.slugs);
}

/// The hold is that of the same cut without its skims, whatever the plate: the
/// smallest plate that main refuses is refused with skims too.
#[test]
fn the_skims_change_nothing_of_the_hold() {
    let hold = |v: WireVerdict| v.findings.into_iter().filter(|f| !matches!(f, WireFinding::Gouge { .. })).collect::<Vec<_>>();
    let mut refused = 0;
    for stock in [5.05, 5.1, 5.2, 5.3, 5.5, 5.8, 6.0, 8.0, 15.0] {
        let ((bare, m), (pts, _)) = (path(0), path(1));
        let (without, with) = (hold(job(&bare, m, CutSide::Die, &[], stock)), hold(job(&pts, m, CutSide::Die, &[KS], stock)));
        assert_eq!(without, with, "plate {stock}");
        refused += usize::from(!with.is_empty());
    }
    assert!(refused > 0, "one of the plates is too small to hold");
}

#[test]
fn a_main_cut_that_closes_is_refused_with_skims_after_it() {
    let h = 5.0 - K;
    let closed = [(-h, 0.0), (-h, -h), (h, -h), (h, h), (-h, h), (-h, 0.0), (0.0, 0.0)];
    let mut pts = closed.repeat(2);
    pts.extend(&path(1).0[path(0).0.len()..]);
    let v = job(&pts, closed.len(), CutSide::Die, &[KS], 15.0);
    assert!(v.findings.iter().any(|f| matches!(f, WireFinding::TabsDoNotHold { .. })) && !v.held, "{v:?}");
}

/// A skim read at the rough cut's kerf would be wrong in both directions.
#[test]
fn each_skim_is_judged_at_its_own_kerf() {
    let (pts, m) = path(1);
    let v = job(&pts, m, CutSide::Die, &[KS + 0.03], 15.0);
    assert!(v.findings.iter().any(|f| matches!(f, WireFinding::Gouge { .. })), "{:?}", v.findings);
}

#[test]
fn passes_that_the_path_does_not_hold_are_refused() {
    let (pts, m) = path(1);
    for (cutoff, side, skims, want) in [
        (m, CutSide::Die, vec![KS, KS], "2 skim pass(es) after its main cut - regenerate it"),
        (m + 1, CutSide::Die, vec![KS], "regenerate it"),
        (m, CutSide::Die, vec![f64::NAN], "is not a positive number"),
        (m, CutSide::Punch, vec![KS], "only a die is cut with tabs and skims together"),
    ] {
        let v = job(&pts, cutoff, side, &skims, 15.0);
        assert!(matches!(v.findings.as_slice(), [WireFinding::Unreadable(why)] if why.contains(want)), "{want}: {:?}", v.findings);
    }
}
