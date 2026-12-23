//! A punch held by one tab, its passes cut back and forth (#538 x #539,
//! flow slice 53c-2): the passes tile in the punch's order (main cut,
//! each skim, the tab cut last), each judged at its own kerf, and the
//! hold law runs after EVERY pass - the first pass that frees the punch
//! is named. Hand paths: a connector into the tab, the tab cut before
//! skim 2, a mark that puts the up connector into the tab cut, and a
//! mark count the cut does not state.
//! Provenance: our own fixtures (a square punch of `tabbed_tests`).

use super::super::*;
use super::TabbedCut;
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Loop;
use crate::geometry::Point3;

/// The rough's and the tab cut's offset, and the two skims'.
const K: f64 = 0.2;
const K1: f64 = 0.15;
const K2: f64 = 0.1;
/// The tab: X-1..1 on the top side of the square punch (half 5).
const T: f64 = 1.0;
const START: (f64, f64) = (-3.0, 8.0);

fn square(h: f64) -> Region {
    let l = Loop::new(vec![Point2::new(-h, -h), Point2::new(h, -h), Point2::new(h, h), Point2::new(-h, h)]).expect("loop");
    Region::new(vec![l]).expect("region")
}

fn walk(pts: &[(f64, f64)]) -> Toolpath {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(START.0, START.1));
    for &(x, y) in pts {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    b.finish()
}

fn job(tp: &Toolpath, skims: Vec<f64>, tabbed: TabbedCut) -> WireVerdict {
    let sections = [0.001, 6.0].iter().map(|&z| WireSection { z, part: square(5.0), stock: Some(square(15.0)) }).collect();
    judge(&WireJob {
        path: tp,
        kerf_offset: K,
        skim_offsets: skims,
        side: CutSide::Punch,
        start: Some(Point2::new(START.0, START.1)),
        sections,
        tabbed: Some(tabbed),
        capture: false,
        taper: false,
        burnout: false,
        verify_tol: 0.0,
        taper_chord: false,
    })
}

/// One lap at offset `k` from edge `from_hi` of the tab to the other:
/// from the high edge (X+) clockwise round to the low edge, or back.
fn lap(k: f64, from_hi: bool) -> Vec<(f64, f64)> {
    let h = 5.0 + k;
    let e = T + k;
    if from_hi {
        vec![(h, h), (h, -h), (-h, -h), (-h, h), (-e, h)]
    } else {
        vec![(-h, h), (-h, -h), (h, -h), (h, h), (e, h)]
    }
}

/// The sketch on a square: lead to the tab's low edge, the main cut
/// round to the high edge, skim 1 back, skim 2 forth, the up connector,
/// the tab cut on the rough line; the ranges as the marks state them.
fn shuttle() -> (Vec<(f64, f64)>, TabbedCut) {
    let (er, e1, e2) = (T + K, T + K1, T + K2);
    let (hr, h1, h2) = (5.0 + K, 5.0 + K1, 5.0 + K2);
    let mut all = vec![(-er, hr)];
    all.extend(lap(K, false));
    let s1 = all.len();
    all.push((e1, h1));
    all.extend(lap(K1, true));
    let s2 = all.len();
    all.push((-e2, h2));
    all.extend(lap(K2, false));
    all.push((er, hr));
    let c = all.len();
    all.push((-er, hr));
    (all, TabbedCut { cutoff: c..c + 1, skims: vec![s1..s2, s2..c] })
}

fn held(v: &WireVerdict) -> Option<usize> {
    v.findings.iter().find_map(|f| match f {
        WireFinding::TabsDoNotHold { pass, .. } => Some(*pass),
        _ => None,
    })
}

/// Done means (design 16): the tab holds after the main cut and after
/// each skim; the tab cut frees the punch, and every pass is clean at
/// its own kerf.
#[test]
fn the_tab_holds_the_punch_after_every_pass_and_the_tab_cut_frees_it() {
    let (pts, cut) = shuttle();
    let v = job(&walk(&pts), vec![K1, K2], cut);
    assert!(v.findings.is_empty(), "{:?}", v.findings);
    assert!(v.held && !v.captured, "{v:?}");
    assert_eq!(v.slugs.len(), 1, "the tab cut frees the punch: {:?}", v.slugs);
    assert!(v.slugs[0].product_area > SLUG_AREA_TOL, "{:?}", v.slugs);
}

/// Design 16: skim 1's connector runs into the tab and across it - the
/// first pass that frees the punch is named (skim 1), not the last.
#[test]
fn a_connector_into_the_tab_is_named_by_its_own_pass() {
    let (mut pts, cut) = shuttle();
    let s1 = cut.skims[0].start;
    // Skim 1's connector crosses the tab at its own offset.
    pts[s1] = (-T - K1, 5.0 + K1);
    let v = job(&walk(&pts), vec![K1, K2], cut);
    assert_eq!(held(&v), Some(1), "{:?}", v.findings);
    assert!(!v.held, "{v:?}");
    let said = v.findings.iter().map(WireFinding::describe).collect::<Vec<_>>().join("\n");
    assert!(said.contains("skim 1 already frees the piece") && said.contains("the tab does not hold it through every pass"), "{said}");
}

/// Design 16: the tab cut laid before skim 2 frees the punch while a
/// pass is still to cut - refused at the end of the pass that cut it.
#[test]
fn the_tab_cut_before_skim_2_is_refused() {
    let (pts, cut) = shuttle();
    let s2 = cut.skims[1].start;
    let er = T + K;
    let mut early: Vec<(f64, f64)> = pts[..s2].to_vec();
    // Skim 1 ends at the low edge: up to the rough line, across the gap.
    early.extend([(-er, 5.0 + K), (er, 5.0 + K)]);
    let s2b = early.len();
    early.extend(pts[s2..cut.cutoff.start].iter().copied());
    let c = early.len();
    early.push((-er, 5.0 + K));
    let marked = TabbedCut { cutoff: c..c + 1, skims: vec![cut.skims[0].start..s2b, s2b..c] };
    let v = job(&walk(&early), vec![K1, K2], marked);
    assert!(held(&v).is_some(), "{:?}", v.findings);
}

/// Design 17: a mark one move early puts the up connector into the tab
/// cut, judged at the rough offset - it gouges, never passes.
#[test]
fn a_misplaced_mark_reads_as_a_gouge() {
    let (pts, cut) = shuttle();
    let c = cut.cutoff.start - 1;
    let early = TabbedCut { cutoff: c..pts.len(), skims: vec![cut.skims[0].clone(), cut.skims[1].start..c] };
    let v = job(&walk(&pts), vec![K1, K2], early);
    assert!(v.findings.iter().any(|f| matches!(f, WireFinding::Gouge { .. })), "{:?}", v.findings);
}

fn unreadable(v: &WireVerdict) -> String {
    match v.findings.as_slice() {
        [WireFinding::Unreadable(why)] => why.clone(),
        f => panic!("one unreadable finding, got {f:?}"),
    }
}

/// Design 18 (R8): a mark count the cut does not state, and ranges that
/// do not tile the punch's order, read "regenerate"; a die's order is
/// read as before.
#[test]
fn marks_the_cut_does_not_state_read_regenerate() {
    let (pts, cut) = shuttle();
    let tp = walk(&pts);
    let why = unreadable(&job(&tp, vec![K1, K2, 0.05], cut.clone()));
    assert!(why.contains("the path holds 3 pass mark(s) of a punch cut back and forth, and the cut states 3 skim pass(es) and a tab cut - regenerate it"), "{why}");
    let gap = TabbedCut { cutoff: cut.cutoff.clone(), skims: vec![cut.skims[0].clone(), cut.skims[1].start + 1..cut.skims[1].end] };
    let why = unreadable(&job(&tp, vec![K1, K2], gap));
    assert!(why.contains("do not follow the main cut in order") && why.contains("regenerate"), "{why}");
    let none = TabbedCut { cutoff: cut.cutoff.clone(), skims: vec![0..cut.skims[0].end, cut.skims[1].clone()] };
    assert!(unreadable(&job(&tp, vec![K1, K2], none)).contains("leaving no main cut"));
}

/// The independent read's keyhole (B1 of 53c-1): a 40 x 20 punch with
/// an 8 x 8 cavity open to the top through a neck 6 long, the tab on
/// the cavity floor, the start hole in the cavity. With a neck narrower
/// than 4 offsets the rough burns the whole neck, so the cavity's slug
/// that the tab holds on to is cut out of the plate with the punch: the
/// hold scan at the end of the ROUGH reads "does not hold". A neck
/// wider than that keeps a strip, and the punch is held to the tab cut.
fn keyhole(neck: f64) -> (Toolpath, TabbedCut, Region, Point2) {
    let n = 0.5 * neck;
    let ring = [
        (-20.0, -10.0), (20.0, -10.0), (20.0, 10.0), (n, 10.0), (n, 4.0), (4.0, 4.0),
        (4.0, -4.0), (-4.0, -4.0), (-4.0, 4.0), (-n, 4.0), (-n, 10.0), (-20.0, 10.0),
    ];
    let part = Region::new(vec![Loop::new(ring.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop")]).expect("region");
    // Each corner offset into the waste by `k` (the ring runs counter-
    // clockwise, so the waste is right of travel): the sum of the two
    // edges' outward normals, rectilinear.
    let off = |k: f64| -> Vec<(f64, f64)> {
        let m = ring.len();
        let nrm = |a: (f64, f64), b: (f64, f64)| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = dx.hypot(dy);
            (dy / l, -dx / l)
        };
        (0..m)
            .map(|i| {
                let (p, c, q) = (ring[(i + m - 1) % m], ring[i], ring[(i + 1) % m]);
                let (a, b) = (nrm(p, c), nrm(c, q));
                (c.0 + k * (a.0 + b.0), c.1 + k * (a.1 + b.1))
            })
            .collect()
    };
    // Vertex 6 is (4,-4), 7 is (-4,-4): the floor, the tab X-1..1 on it.
    let lap = |k: f64, from_lo: bool| -> Vec<(f64, f64)> {
        let o = off(k);
        let (lo, hi) = ((-T - k, -4.0 + k), (T + k, -4.0 + k));
        // From the gap's low edge on, counter-clockwise round to the high
        // edge (vertices 7, 8, ..., 11, 0, ..., 6), or back.
        let mut pts: Vec<(f64, f64)> = (7..ring.len()).chain(0..7).map(|i| o[i]).collect();
        pts.insert(0, lo);
        pts.push(hi);
        if !from_lo {
            pts.reverse();
        }
        pts
    };
    let start = Point2::new(-2.0, 0.0);
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(start.x, start.y));
    let rough = lap(K, true);
    let skim = lap(K1, false);
    let mut all: Vec<(f64, f64)> = rough.clone();
    let s1 = all.len();
    all.extend(skim.iter().copied());
    // The up connector, then the tab cut on the rough line.
    let (lo, hi) = (rough[0], rough[rough.len() - 1]);
    all.push(lo);
    let c = all.len();
    all.push(hi);
    for &(x, y) in &all {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    (b.finish(), TabbedCut { cutoff: c..c + 1, skims: std::iter::once(s1..c).collect() }, part, start)
}

fn keyhole_job(neck: f64) -> WireVerdict {
    let (tp, cut, part, start) = keyhole(neck);
    let sections = [0.001, 6.0].iter().map(|&z| WireSection { z, part: part.clone(), stock: Some(square(30.0)) }).collect();
    judge(&WireJob {
        path: &tp,
        kerf_offset: K,
        skim_offsets: vec![K1],
        side: CutSide::Punch,
        start: Some(start),
        sections,
        tabbed: Some(cut),
        capture: false,
        taper: false,
        burnout: false,
        verify_tol: 0.0,
        taper_chord: false,
    })
}

#[test]
fn a_tab_in_a_pocket_whose_neck_the_rough_burns_away_does_not_hold() {
    // 4 offsets of the rough is 0.8 mm: 0.6 is lost, 1.0 keeps a strip.
    let v = keyhole_job(0.6);
    assert_eq!(held(&v), Some(0), "the rough already frees it: {:?}", v.findings);
    let said = v.findings.iter().map(WireFinding::describe).collect::<Vec<_>>().join("\n");
    assert!(said.contains("the main cut already frees the piece") && said.contains("the tabs do not hold it"), "{said}");
    let v = keyhole_job(1.0);
    assert!(v.findings.is_empty() && v.held, "a strip of the neck holds: {:?}", v.findings);
}
