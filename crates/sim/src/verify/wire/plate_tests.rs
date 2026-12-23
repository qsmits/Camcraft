//! The plate law (#8347): a tabbed punch whose main cut's kerf runs off
//! the plate edge at the tab holds nothing - the tab joins it only to a
//! sliver the kerf parts from the plate. A plate edge far off, or one
//! that still joins the sliver to the plate by more than the smallest
//! link, holds; an untabbed punch and a cut with no stock stated read
//! as before.
//! Provenance: our own fixtures (the punch of issue #8347: 40 x 20, one
//! 2 mm tab, kerf offset 0.165 mm, start hole X-23 Y0).

use super::super::*;
use super::{edge_of, loose};
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Loop;
use crate::geometry::Point3;

const K: f64 = 0.165;
const X: f64 = 20.0 + K;
const Y: f64 = 10.0 + K;

fn poly(pts: &[(f64, f64)]) -> Region {
    let l = Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop");
    Region::new(vec![l]).expect("region")
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    poly(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
}

/// The punch's path as the generator lays it: a tab of 2 mm centred at
/// `tx` on the low edge (a gap of 2 + 2k in the wire path), each
/// stretch entered and left along its own kerf, then the cut-off
/// across the gap and back; with the move the cut-off starts at.
fn punch_path(tx: f64) -> (Toolpath, usize) {
    let (l, r) = (tx - 1.0 - K, tx + 1.0 + K);
    let main = [
        (-X, 0.0), (-X, -Y), (l, -Y), (-X, -Y), (-X, 0.0), (-X, Y), (X, Y),
        (X, -Y), (r, -Y), (X, -Y), (X, Y), (-X, Y), (-X, 0.0), (-23.0, 0.0),
    ];
    let off = [(-X, 0.0), (-X, -Y), (l, -Y), (r, -Y), (l, -Y), (-X, -Y), (-X, 0.0), (-23.0, 0.0)];
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(-23.0, 0.0));
    for &(x, y) in main.iter().chain(off.iter()) {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    (b.finish(), main.len())
}

fn untabbed() -> Toolpath {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(-23.0, 0.0));
    for (x, y) in [(-X, 0.0), (-X, -Y), (X, -Y), (X, Y), (-X, Y), (-X, 0.0), (-23.0, 0.0)] {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    b.finish()
}

fn run(tp: &Toolpath, cutoff: Option<usize>, stock: Option<Region>, capture: bool) -> WireVerdict {
    run_wire(tp, cutoff, stock, capture, Some(0.25))
}

/// [`run`] with the cutting wire's diameter `wire`.
fn run_wire(tp: &Toolpath, cutoff: Option<usize>, stock: Option<Region>, capture: bool, wire: Option<f64>) -> WireVerdict {
    let part = rect(-20.0, -10.0, 20.0, 10.0);
    let sections = [0.001, 6.0].iter().map(|&z| WireSection { z, part: part.clone(), stock: stock.clone() }).collect();
    judge(&WireJob {
        path: tp,
        kerf_offset: K,
        skim_offsets: Vec::new(),
        side: CutSide::Punch,
        start: tp.moves.first().map(|m| Point2::new(m.from.x, m.from.y)),
        sections,
        tabbed: cutoff.map(|m| TabbedCut::cutoff_only(m, tp.moves.len())),
        capture,
        taper: false,
        burnout: false,
        verify_tol: 0.0,
        taper_chord: false,
        wire_diameter: wire,
        earlier: None,
    })
}

/// A plate 60 x 40 whose low edge stands `g` below the tab's edge.
fn plate(g: f64) -> Region {
    rect(-30.0, -10.0 - g, 30.0, 30.0 - g)
}

fn tabbed(stock: Region) -> WireVerdict {
    let (tp, m) = punch_path(0.0);
    run(&tp, Some(m), Some(stock), false)
}

fn refused(v: &WireVerdict) -> bool {
    !v.held && v.findings.iter().any(|f| matches!(f, WireFinding::TabsDoNotHold { .. }))
}

/// The tab finding's words.
fn said(v: &WireVerdict) -> String {
    v.findings.iter().find(|f| matches!(f, WireFinding::TabsDoNotHold { .. })).map(WireFinding::describe).unwrap_or_default()
}

/// The plate-edge words (#8347), never the enclosing cut's.
fn plate_words(v: &WireVerdict, side: &str) -> bool {
    let s = said(v);
    s.contains(&format!("the main cut runs off the plate {side}: the tab holds only a loose strip"))
        && s.contains("Put the tab on a side with more plate behind it, or use a bigger plate")
        && !s.contains("encloses it")
}

/// The steel left that the tab finding measured, mm.
fn left(v: &WireVerdict) -> Option<f64> {
    v.findings.iter().find_map(|f| match f {
        WireFinding::TabsDoNotHold { link: Some(l), .. } => Some(l.left),
        _ => None,
    })
}

fn held(v: &WireVerdict) -> bool {
    v.held && v.plate && v.findings.is_empty() && v.slugs.len() == 1 && (v.slugs[0].product_area - 800.0).abs() < 0.01
}

#[test]
fn a_tab_on_a_sliver_at_the_plate_edge_holds_nothing() {
    for g in [0.1, 0.3] {
        let v = tabbed(plate(g));
        assert!(refused(&v), "plate edge {g} mm beyond the tab: {v:?}");
        let side = format!("at Y{:.3}", -10.0 - g);
        assert!(plate_words(&v, &side), "the finding names the plate edge {side}: {}", said(&v));
    }
    let v = tabbed(plate(5.0));
    assert!(held(&v), "the control, 5 mm of plate beyond the tab: {v:?}");
}

/// The plate edge cuts the sliver off from the left up to X`a`; right
/// of it the plate goes on, joining the sliver to the plate by a neck
/// of `1 - a` mm (between the notch and the kerf's round end at X1.0).
/// The least link is the cutting wire's diameter (#8347, the owner).
fn notched(a: f64) -> Region {
    poly(&[(-30.0, -10.1), (a, -10.1), (a, -15.0), (30.0, -15.0), (30.0, 30.0), (-30.0, 30.0)])
}

fn notched_with(a: f64, wire: f64) -> WireVerdict {
    let (tp, m) = punch_path(0.0);
    run_wire(&tp, Some(m), Some(notched(a)), false, Some(wire))
}

#[test]
fn a_plate_edge_over_part_of_the_tab_holds_by_the_link_left() {
    // 1.0 and 0.26 mm of steel hold on a 0.25 mm wire.
    for a in [0.0, 0.74] {
        let v = notched_with(a, 0.25);
        assert!(held(&v), "a link of {:.2} mm > 0.25 mm: {v:?}", 1.0 - a);
    }
    // 0.24 and 0.05 mm do not, and the finding says how much is left
    // (measured within the 5 um arc tolerance of the kerf's round end).
    for (a, want) in [(0.76, 0.24), (0.95, 0.05)] {
        let v = notched_with(a, 0.25);
        assert!(refused(&v), "a link of {want} mm < 0.25 mm: {v:?}");
        assert!(left(&v).is_some_and(|l| (l - want).abs() < 0.005), "{want}: {}", said(&v));
        let s = said(&v);
        assert!(s.contains("mm of steel is left, at least 0.250 mm is needed") && s.contains("the tabs do not hold it"), "{s}");
    }
}

/// The limit follows the wire: 0.28 mm of steel holds on a 0.25 mm
/// wire and not on a 0.30 mm one; an unknown wire is not judged.
#[test]
fn the_least_link_is_the_cutting_wires_diameter() {
    assert!(held(&notched_with(0.72, 0.25)), "0.28 mm on a 0.25 mm wire");
    let v = notched_with(0.72, 0.30);
    assert!(refused(&v) && said(&v).contains("mm of steel is left, at least 0.300 mm is needed"), "{}", said(&v));
    assert!(left(&v).is_some_and(|l| (l - 0.28).abs() < 0.005), "{}", said(&v));
    let (tp, m) = punch_path(0.0);
    let v = run_wire(&tp, Some(m), Some(notched(0.0)), false, None);
    assert!(!v.held && v.findings.iter().any(|f| f.describe().contains("the cutting wire's diameter is not stated")), "{v:?}");
    assert_eq!(link_min(Some(0.25)), Ok(0.25));
    assert!(link_min(Some(0.0)).is_err() && link_min(Some(f64::NAN)).is_err() && link_min(None).is_err());
}

/// A tab narrower than the wire (the generator refuses it by name; a
/// path that states one anyway) holds nothing: the tab is the link.
#[test]
fn a_tab_narrower_than_the_wire_holds_nothing() {
    // A gap of 0.1 + 2k in the wire path leaves a 0.1 mm tab.
    let (l, r) = (-0.05 - K, 0.05 + K);
    let main = [
        (-X, 0.0), (-X, -Y), (l, -Y), (-X, -Y), (-X, 0.0), (-X, Y), (X, Y),
        (X, -Y), (r, -Y), (X, -Y), (X, Y), (-X, Y), (-X, 0.0), (-23.0, 0.0),
    ];
    let off = [(-X, 0.0), (-X, -Y), (l, -Y), (r, -Y), (l, -Y), (-X, -Y), (-X, 0.0), (-23.0, 0.0)];
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(-23.0, 0.0));
    for &(x, y) in main.iter().chain(off.iter()) {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    let tp = b.finish();
    let v = run(&tp, Some(main.len()), Some(plate(5.0)), false);
    assert!(refused(&v) && said(&v).contains("mm of steel is left, at least 0.250 mm is needed"), "{}", said(&v));
    assert!(left(&v).is_some_and(|l| (l - 0.1).abs() < 0.005), "{}", said(&v));
}

#[test]
fn a_tab_at_a_plate_corner_holds_nothing() {
    let (tp, m) = punch_path(18.0);
    let v = run(&tp, Some(m), Some(rect(-30.0, -10.1, 20.1, 30.0)), false);
    assert!(refused(&v), "both plate edges cut by the kerf at the tab: {v:?}");
    assert!(plate_words(&v, "at Y-10.100"), "{}", said(&v));
    let v = run(&tp, Some(m), Some(rect(-30.0, -15.0, 25.0, 30.0)), false);
    assert!(held(&v), "the control, the corner 5 mm off: {v:?}");
}

#[test]
fn an_untabbed_punch_and_a_cut_with_no_stock_read_as_before() {
    let v = run(&untabbed(), None, Some(plate(0.1)), true);
    assert!(v.findings.is_empty() && v.captured && v.plate, "{v:?}");
    assert_eq!(v.slugs.len(), 1, "the punch alone drops: {:?}", v.slugs);
    assert!((v.slugs[0].area - 800.0).abs() < 0.01, "{:?}", v.slugs);
    // No stock stated: the hold is judged against the cut alone and says so.
    let (tp, m) = punch_path(0.0);
    let v = run(&tp, Some(m), None, false);
    assert!(v.held && !v.plate && v.findings.is_empty(), "{v:?}");
}

/// The law itself: the clamped plate keeps the outline, a piece parted
/// from it is loose, and an empty stock section judges nothing.
#[test]
fn loose_reads_the_plate_and_the_link() {
    let stock = rect(0.0, 0.0, 10.0, 10.0);
    // A cut across the plate at X4..4.5: the narrow side drops.
    let rest = stock.difference(&rect(4.0, -1.0, 4.5, 11.0)).expect("cut");
    let l = loose(&rest, &stock, &Region::empty(), 0.25).expect("reads").expect("judged");
    assert_eq!(l.pieces.len(), 1);
    assert!((l.pieces[0].0.area() - 40.0).abs() < 0.02, "{}", l.pieces[0].0.area());
    // On a 0.25 mm wire a neck of 0.24 mm parts and one of 0.26 mm joins;
    // the parted one says the steel left.
    for (neck, parts) in [(0.24, 1), (0.26, 0)] {
        let rest = stock.difference(&rect(4.0, neck, 4.5, 11.0)).expect("cut");
        let l = loose(&rest, &stock, &Region::empty(), 0.25).expect("reads").expect("judged");
        assert_eq!(l.pieces.len(), parts, "a neck of {neck} mm");
        if let (Some((_, core)), Some(plate)) = (l.pieces.first(), l.plate.as_ref()) {
            let link = super::link_of(&rest, core, plate, 0.25).expect("reads").expect("joined");
            assert!((link.left - neck).abs() < 1e-3 && link.need == 0.25, "{link:?}");
        }
    }
    assert!(loose(&rest, &Region::empty(), &Region::empty(), 0.25).expect("reads").is_none());
}

/// The plate edge a loose piece stands on, in the finding's words: one
/// side, a corner, or more sides than one axis value names.
#[test]
fn edge_of_names_the_side_or_the_corner() {
    let stock = rect(0.0, 0.0, 10.0, 10.0);
    let corner = stock.difference(&rect(2.0, -1.0, 2.5, 2.5).union(&rect(-1.0, 2.0, 2.5, 2.5)).expect("L")).expect("cut");
    let l = loose(&corner, &stock, &Region::empty(), 0.25).expect("reads").expect("judged");
    assert_eq!(l.pieces.len(), 1);
    let e = edge_of(&l.pieces[0].0, &stock);
    assert_eq!(e, Some(PlateEdge::Corner(0.0, 0.0)));
    assert_eq!(e.map(PlateEdge::said).as_deref(), Some("at the plate corner X0.000 Y0.000"));
    let side = stock.difference(&rect(4.0, -1.0, 4.5, 11.0)).expect("cut");
    let l = loose(&side, &stock, &Region::empty(), 0.25).expect("reads").expect("judged");
    assert_eq!(l.pieces.iter().map(|(p, _)| edge_of(p, &stock)).collect::<Vec<_>>(), vec![Some(PlateEdge::Edge)]);
    let inner = rect(4.0, 4.0, 6.0, 6.0);
    assert_eq!(edge_of(&inner, &stock), None, "a piece off the outline: the plate edge is not why");
    assert_eq!(PlateEdge::X(20.1).said(), "at X20.100");
}

/// A punch with its one tab at the middle of its left side (X-20), the
/// start hole at X-23 Y5; the move the cut-off starts at.
fn side_tab_path() -> (Toolpath, usize) {
    let (lo, hi) = (-1.0 - K, 1.0 + K);
    let main = [
        (-X, 5.0), (-X, hi), (-X, 5.0), (-X, Y), (X, Y), (X, -Y), (-X, -Y), (-X, lo),
        (-X, -Y), (X, -Y), (X, Y), (-X, Y), (-X, 5.0), (-23.0, 5.0),
    ];
    let off = [(-X, 5.0), (-X, hi), (-X, lo), (-X, hi), (-X, 5.0), (-23.0, 5.0)];
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(-23.0, 5.0));
    for &(x, y) in main.iter().chain(off.iter()) {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    (b.finish(), main.len())
}

/// P2 of the review: a 20 mm punch from a bar 20.4 mm wide, its tab on
/// the side of the long clamped end. The kerf runs off both bar faces,
/// so the bar's far end drops - scrap, said - while the tab holds the
/// punch to the clamped bar: held, no finding.
#[test]
fn scrap_that_holds_none_of_the_part_is_said_not_refused() {
    let (tp, m) = side_tab_path();
    let v = run(&tp, Some(m), Some(rect(-60.0, -10.2, 26.0, 10.2)), false);
    assert!(held(&v), "the punch hangs on its tab to the clamped bar: {v:?}");
    assert_eq!(v.scrap.len(), 1, "the bar's far end drops: {:?}", v.scrap);
    assert!(v.scrap[0].area > 100.0 && v.scrap[0].product_area < SLUG_AREA_TOL && v.scrap[0].at.x > 20.0, "{:?}", v.scrap);
    let said = scrap_said(&v.scrap).unwrap_or_default();
    assert!(said.contains("a scrap of") && said.contains("it holds none of the part"), "{said}");
    // The bar's far end 0.2 mm from the punch: no end piece, no scrap.
    let v = run(&tp, Some(m), Some(rect(-60.0, -10.2, 20.2, 10.2)), false);
    assert!(held(&v) && v.scrap.is_empty(), "{v:?}");
}

/// P3 of the review: a stock box equal to the part, or 0.1 / 0.3 mm
/// larger all round: the kerf burns the whole frame and nothing stays
/// outside the cut to hold the punch - the punch is no plate.
#[test]
fn a_stock_no_larger_than_the_kerf_holds_nothing() {
    // #8347 C: 0.46 to 0.57 mm larger leaves a frame of 0.13 to 0.24 mm
    // beyond the 0.33 mm kerf - thinner than the 0.25 mm wire: no plate.
    for d in [0.0, 0.1, 0.3, 0.46, 0.5, 0.57] {
        let v = tabbed(rect(-20.0 - d, -10.0 - d, 20.0 + d, 10.0 + d));
        assert!(refused(&v), "stock {d} mm larger than the part: {v:?}");
    }
    let v = tabbed(rect(-20.7, -10.7, 20.7, 10.7));
    assert!(held(&v), "a frame of 0.37 mm holds: {v:?}");
    let v = tabbed(rect(-25.0, -15.0, 25.0, 15.0));
    assert!(held(&v), "the control, 5 mm of plate all round: {v:?}");
}

/// What an earlier cut takes out of the plate: the swept kerf and all
/// it encloses; a posed path is not read.
#[test]
fn taken_is_the_kerf_and_what_it_encloses() {
    let t = taken(&untabbed(), K, &[], CutSide::Punch, None).expect("reads");
    // The ring's outer edge stands 2k off the part; the lead slot adds
    // about 2.8 x 2k.
    let want = (40.0 + 4.0 * K) * (20.0 + 4.0 * K);
    assert!(t.area() > want && t.area() < want + 1.5, "{} vs {want}", t.area());
    assert!(t.contains(Point2::new(0.0, 0.0)), "the punch has left the plate");
    assert!(taken(&untabbed(), 0.0, &[], CutSide::Punch, None).is_err());
}

/// S3 of the final review: an earlier cut takes out what each of its
/// passes burns at that pass's own offset. A rough at X60.165 (k 0.165)
/// and a skim at X60.145 (k 0.145) both stop at X60.000: no steel left
/// of X60 is taken.
#[test]
fn an_earlier_cut_takes_each_pass_at_its_own_offset() {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(60.165, -5.0));
    b.push(MoveKind::Feed, p(60.165, 55.0), None);
    b.push(MoveKind::Rapid, p(60.145, 55.0), None);
    b.push(MoveKind::Feed, p(60.145, -5.0), None);
    let t = taken(&b.finish(), K, &[0.145], CutSide::Open, None).expect("reads");
    assert!(!t.contains(Point2::new(59.99, 25.0)), "the skim burns to X60.000, not X59.980");
    assert!(t.contains(Point2::new(60.1, 25.0)));
}

/// S3: a rapid carries no wire and cuts nothing: steel on its line stays.
#[test]
fn an_earlier_cut_takes_nothing_along_a_rapid() {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(60.165, -5.0));
    b.push(MoveKind::Feed, p(60.165, 55.0), None);
    b.push(MoveKind::Rapid, p(30.0, 25.0), None);
    b.push(MoveKind::Feed, p(30.0, 26.0), None);
    let t = taken(&b.finish(), K, &[0.145], CutSide::Open, None).expect("reads");
    assert!(!t.contains(Point2::new(45.0825, 40.0)), "the travel's line is steel still");
}
