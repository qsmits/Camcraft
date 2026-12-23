//! The pass ranges of a tabbed cut with skims (#539 x #538, flow slice
//! 53b): a die's main cut frees nothing, its tab cut-off frees the slug
//! with no capture stated, and its skims after the slug is out are
//! judged each at its own kerf; a skim count the path does not hold and
//! ranges out of the side's order are refused by name, never judged at a
//! guess (a punch's own order: `punch_tests`).
//! Provenance: our own fixtures (the square of `hold_tests`).

use super::super::*;
use super::TabbedCut;
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Loop;
use crate::geometry::Point3;

const K: f64 = 0.2;
const KS: f64 = 0.15;
const H: f64 = 5.0 - K;
const HS: f64 = 5.0 - KS;

fn square(h: f64) -> Region {
    let l = Loop::new(vec![Point2::new(-h, -h), Point2::new(h, -h), Point2::new(h, h), Point2::new(-h, h)]).expect("loop");
    Region::new(vec![l]).expect("region")
}

fn walk(pts: &[(f64, f64)]) -> Toolpath {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(0.0, 0.0));
    for &(x, y) in pts {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    b.finish()
}

fn job(tp: &Toolpath, side: CutSide, skims: Vec<f64>, tabbed: TabbedCut) -> WireVerdict {
    let sections = [0.001, 6.0].iter().map(|&z| WireSection { z, part: square(5.0), stock: Some(square(15.0)) }).collect();
    judge(&WireJob {
        path: tp,
        kerf_offset: K,
        skim_offsets: skims,
        side,
        start: Some(Point2::new(0.0, 0.0)),
        sections,
        tabbed: Some(tabbed),
        capture: false,
        taper: false,
        burnout: false,
        verify_tol: 0.0,
        taper_chord: false,
    })
}

/// The main cut leaving one tab on the top side (X-1..1), the cut-off
/// across it, then `laps` full skim laps at `HS`; the move ranges.
fn die_path(laps: usize) -> (Vec<(f64, f64)>, TabbedCut) {
    let mut all = vec![
        (-H, 0.0), (-H, -H), (H, -H), (H, H), (1.0, H),
        (H, H), (H, -H), (-H, -H), (-H, 0.0), (-H, H), (-1.0, H),
        (-H, H), (-H, 0.0), (0.0, 0.0),
    ];
    let m = all.len();
    all.extend([(-H, 0.0), (-H, H), (-1.0, H), (1.0, H), (-1.0, H), (-H, H), (-H, 0.0), (0.0, 0.0)]);
    let c = all.len();
    let mut skims = Vec::new();
    for _ in 0..laps {
        let s = all.len();
        all.extend([(-HS, 0.0), (-HS, -HS), (HS, -HS), (HS, HS), (-HS, HS), (-HS, 0.0), (0.0, 0.0)]);
        skims.push(s..all.len());
    }
    (all, TabbedCut { cutoff: m..c, skims })
}

/// Done means: a die's main cut frees nothing, the tab cut-off frees
/// the slug with no capture stated, and both skims after it are judged
/// clean at their own kerf.
#[test]
fn a_die_holds_its_slug_until_the_cut_off_and_skims_after_it() {
    let (pts, cut) = die_path(2);
    let tp = walk(&pts);
    let v = job(&tp, CutSide::Die, vec![KS, KS], cut);
    assert!(v.findings.is_empty(), "{:?}", v.findings);
    assert!(v.held && !v.captured, "{v:?}");
    assert_eq!(v.slugs.len(), 1, "the cut-off frees the slug: {:?}", v.slugs);
    assert!(v.slugs[0].product_area < SLUG_AREA_TOL, "{:?}", v.slugs);
}

/// A skim judged at the rough kerf would read as a gouge: each skim is
/// judged at its own offset, so a skim nearer than its own kerf allows
/// is still caught.
#[test]
fn each_die_skim_is_judged_at_its_own_kerf() {
    let (pts, cut) = die_path(1);
    let tp = walk(&pts);
    let v = job(&tp, CutSide::Die, vec![KS + 0.03], cut);
    assert!(v.findings.iter().any(|f| matches!(f, WireFinding::Gouge { .. })), "{:?}", v.findings);
}

/// A main cut that already closes frees the slug before the cut-off:
/// the tabs hold nothing, with skims after it too.
#[test]
fn a_main_cut_that_closes_is_refused_with_skims_after_it() {
    let closed = [(-H, 0.0), (-H, -H), (H, -H), (H, H), (-H, H), (-H, 0.0), (0.0, 0.0)];
    let mut pts = closed.to_vec();
    let m = pts.len();
    pts.extend(closed);
    let c = pts.len();
    pts.extend([(-HS, 0.0), (-HS, -HS), (HS, -HS), (HS, HS), (-HS, HS), (-HS, 0.0), (0.0, 0.0)]);
    let n = pts.len();
    let v = job(&walk(&pts), CutSide::Die, vec![KS], TabbedCut { cutoff: m..c, skims: std::iter::once(c..n).collect() });
    assert!(v.findings.iter().any(|f| matches!(f, WireFinding::TabsDoNotHold { .. })), "{:?}", v.findings);
    assert!(!v.held, "{v:?}");
}

fn unreadable(v: &WireVerdict) -> String {
    match v.findings.as_slice() {
        [WireFinding::Unreadable(why)] => why.clone(),
        f => panic!("one unreadable finding, got {f:?}"),
    }
}

/// A skim count the path does not hold, ranges out of the die's order,
/// and a die's ranges read as a punch's are each refused by name.
#[test]
fn passes_that_cannot_be_read_are_refused_by_name() {
    let (pts, cut) = die_path(1);
    let tp = walk(&pts);
    // A skim added after the path was generated.
    let why = unreadable(&job(&tp, CutSide::Die, vec![KS, KS], cut.clone()));
    assert!(why.contains("holds 1 skim pass(es)") && why.contains("the cut states 2") && why.contains("regenerate"), "{why}");
    // The skim before the cut-off: not the die's order.
    let s = cut.skims[0].clone();
    let swapped = TabbedCut { cutoff: s.clone(), skims: std::iter::once(cut.cutoff.clone()).collect() };
    let why = unreadable(&job(&tp, CutSide::Die, vec![KS], swapped));
    assert!(why.contains("do not follow the main cut in order") && why.contains("regenerate"), "{why}");
    // A path that ends past the last range.
    let short = TabbedCut { cutoff: cut.cutoff.clone(), skims: std::iter::once(s.start..s.end - 1).collect() };
    assert!(unreadable(&job(&tp, CutSide::Die, vec![KS], short)).contains("regenerate"));
    // A die's ranges read as a punch's (flow 53c-2: main, skims, the tab
    // cut last) do not tile: refused, never judged at a guess.
    let why = unreadable(&job(&tp, CutSide::Punch, vec![KS], cut));
    assert!(why.contains("the skims and the tab cut do not follow the main cut in order") && why.contains("regenerate"), "{why}");
}
