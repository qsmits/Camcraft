//! The pass plan of a tabbed cut with skims (#538 x #539, flow slice
//! 53a): a die cuts main, tab cut, then full skim laps; the passes read
//! back from the return-count law; every neighbouring refusal still
//! stands. A punch's passes (back and forth from one tab, slice 53c)
//! are `shuttle_tests`.
//!
//! The wire, gaps and tab sizes below are SYNTHETIC - plausible sizes,
//! from no machine's manual (#290 D4, D10).

use super::*;
use crate::cl::Move;

const WIRE: f64 = 0.25;
const GAP: f64 = 0.04;
/// Wire radius + gap: the rough pass's and the tab cut-off's offset.
const K: f64 = 0.165;
/// The two skims' offsets (gaps 0.02 and 0.01).
const K1: f64 = 0.145;
const K2: f64 = 0.135;
const W: f64 = 1.0;

fn params(side: WireSide, start: (f64, f64), at: &[(f64, f64)]) -> WireParams {
    WireParams {
        wire_diameter: WIRE,
        gap: GAP,
        condition: "C110".into(),
        side,
        start: Some(Point2::new(start.0, start.1)),
        plane_z: -12.0,
        tabs: Some(TabParams {
            count: Some(at.len() as u32),
            width: Some(W),
            at: at.iter().map(|&(x, y)| Point2::new(x, y)).collect(),
            cutoff: Some(("C130".into(), K)),
        }),
        stock: None,
        clearance: 1.0,
        sharp_corners: false,
        overlap: 0.0,
    }
}

/// A die from the middle, tabs mid-top and mid-bottom; its square
/// corners are accepted at the wire's own radius (#3207).
fn die() -> WireParams {
    WireParams { sharp_corners: true, ..params(WireSide::Die, (0.0, 0.0), &[(0.0, 10.0), (0.0, -10.0)]) }
}

/// A punch from the left, both tabs on its left side.
fn punch() -> WireParams {
    params(WireSide::Punch, (-30.0, 0.0), &[(-20.0, 5.0), (-20.0, -5.0)])
}

fn rect() -> [Loop; 1] {
    [Loop::new(vec![Point2::new(-20.0, -10.0), Point2::new(20.0, -10.0), Point2::new(20.0, 10.0), Point2::new(-20.0, 10.0)]).unwrap()]
}

fn skim(id: &str, gap: f64, reverse: bool) -> WirePass {
    WirePass { condition: id.into(), wire_diameter: WIRE, gap, reverse }
}

fn two_skims(reverse: bool) -> [WirePass; 2] {
    [skim("S1", 0.02, false), skim("S2", 0.01, reverse)]
}

fn returns(path: &Toolpath, start: (f64, f64)) -> usize {
    path.moves.iter().filter(|m| (m.to.x - start.0).hypot(m.to.y - start.1) < 1e-6).count()
}

/// Whether a move of `moves` cuts along the line `fixed` (x when
/// `vertical`, else y) inside the gap `c ± h` - a feed over a tab.
fn over_gap(moves: &[Move], vertical: bool, fixed: f64, c: f64, h: f64) -> bool {
    moves.iter().any(|m| {
        let (f0, f1, a, b) = if vertical { (m.from.x, m.to.x, m.from.y, m.to.y) } else { (m.from.y, m.to.y, m.from.x, m.to.x) };
        (f0 - fixed).abs() < 1e-6 && (f1 - fixed).abs() < 1e-6 && a.min(b) < c + h - 1e-6 && a.max(b) > c - h + 1e-6
    })
}

/// A die: main (tabbed) · tab cut · skims as full laps, in that order;
/// T + T + S returns; no main-cut move across a gap; a die skim may be
/// reversed.
#[test]
fn a_die_cuts_main_then_the_tab_cut_then_each_skim_as_a_full_lap() {
    let path = wire_passes(&rect(), &[], &die(), &two_skims(true)).unwrap();
    assert_eq!(returns(&path, (0.0, 0.0)), 2 + 2 + 2);
    let s = plan_split(&path, Point2::new(0.0, 0.0), 2, 2, WireSide::Die).expect("a die plan");
    assert!(s.cutoff.start > 0 && s.cutoff.end == s.skims[0].start && s.skims[0].end == s.skims[1].start);
    assert_eq!(s.skims[1].end, path.moves.len());
    let (main, cut) = (&path.moves[..s.cutoff.start], &path.moves[s.cutoff.clone()]);
    let h = W * 0.5 + K;
    for y in [10.0 - K, -(10.0 - K)] {
        assert!(!over_gap(main, false, y, 0.0, h), "the main cut leaves the tab at y {y}");
        assert!(over_gap(cut, false, y, 0.0, h), "the tab cut crosses the tab at y {y} on the main cut's line");
    }
    // Each skim: a full lap at its own offset, over where the tabs were.
    for (r, k) in s.skims.iter().zip([K1, K2]) {
        let lap = &path.moves[r.clone()];
        assert!(over_gap(lap, false, 10.0 - k, 0.0, h) && over_gap(lap, false, -(10.0 - k), 0.0, h), "skim at {k}");
        assert!(lap.iter().all(|m| m.to.x.abs() <= 20.0 - k + 1e-9 && m.to.y.abs() <= 10.0 - k + 1e-9), "skim at {k}");
    }
    let said = path.notes.join("\n");
    assert!(said.contains("taken out before skim 1") && said.contains("skim 2 - condition S2") && said.contains("clockwise (reversed), a full lap"), "{said}");
}

/// A tabbed path without skims is cut and split exactly as before.
#[test]
fn an_old_tabbed_path_without_skims_splits_as_before() {
    for (p, start) in [(die(), (0.0, 0.0)), (punch(), (-30.0, 0.0))] {
        let path = wire_contour(&rect(), &[], &p).unwrap();
        assert_eq!(wire_passes(&rect(), &[], &p, &[]).unwrap(), path);
        let home: Vec<usize> = path.moves.iter().enumerate().filter(|(_, m)| (m.to.x - start.0).hypot(m.to.y - start.1) < 1e-6).map(|(i, _)| i).collect();
        assert_eq!(home.len(), 4);
        let at = Point2::new(start.0, start.1);
        assert_eq!(cutoff_split(&path, at, 2), Some(home[1] + 1));
        for side in [WireSide::Die, WireSide::Punch] {
            assert_eq!(plan_split(&path, at, 2, 0, side), Some(PlanSplit { cutoff: home[1] + 1..path.moves.len(), skims: Vec::new(), ways: Vec::new(), run_out: None }));
        }
        assert!(path.notes.iter().any(|n| n.contains("the tab cut-off follows the main cut with condition C130")));
    }
}

/// Any other count of returns reads `None`: regenerate, never guess.
#[test]
fn a_count_mismatch_reads_none() {
    let start = Point2::new(0.0, 0.0);
    let path = wire_passes(&rect(), &[], &die(), &two_skims(false)).unwrap();
    assert!(plan_split(&path, start, 2, 2, WireSide::Die).is_some());
    assert_eq!(plan_split(&path, start, 2, 1, WireSide::Die), None);
    assert_eq!(plan_split(&path, start, 1, 2, WireSide::Die), None);
    assert_eq!(plan_split(&path, start, 2, 2, WireSide::Punch), None);
    assert_eq!(plan_split(&path, start, 0, 2, WireSide::Die), None);
    for side in [WireSide::Left, WireSide::Right, WireSide::Centre] {
        assert_eq!(plan_split(&path, start, 2, 2, side), None);
    }
    assert_eq!(cutoff_split(&path, start, 2), None, "a plan with skims is not an old tabbed path");
    let mut tail = path.clone();
    if let Some(m) = tail.moves.last().copied() {
        tail.moves.push(Move::new(m.kind, m.to, Point3::new(1.0, 1.0, m.to.z), None));
    }
    assert_eq!(plan_split(&tail, start, 2, 2, WireSide::Die), None, "a path that does not end home");
}

/// Tabs with skims stay refused beside an overlap, on an open run's
/// side and on a burnout - each by name. (A taper and a 4-axis cut take
/// no skims in this crate: the operation's door refuses them.)
#[test]
fn tabs_with_skims_stay_refused_beside_every_other_setting() {
    let skims = two_skims(false);
    let lapped = WireParams { overlap: 0.5, ..die() };
    let e = wire_passes(&rect(), &[], &lapped, &skims).unwrap_err().to_string();
    assert!(e.contains("a closing overlap is stated with tabs"), "{e}");
    for side in [WireSide::Left, WireSide::Right, WireSide::Centre] {
        let open = WireParams { side, ..die() };
        let e = check_passes(&open, &skims).unwrap_err().to_string();
        assert!(e.contains(&format!("skim pass(es) on a {} cut", side.word())), "{e}");
        let e = wire_passes(&[], &[vec![Point2::new(-30.0, 0.0), Point2::new(30.0, 0.0)]], &open, &skims).unwrap_err().to_string();
        assert!(e.contains("skim pass(es) on a"), "{e}");
    }
    let e = wire_burnout(&rect(), &[], &die(), 0.5).unwrap_err().to_string();
    assert!(e.contains("tabs are stated on a burnout"), "{e}");
    // The rough pass's own neighbours: a reversed tabbed pass and tabs
    // on an open run.
    let e = cut_pass(&rect(), &[], &die(), true).unwrap_err().to_string();
    assert!(e.contains("a reversed pass is stated with tabs"), "{e}");
    let e = wire_contour(&[], &[vec![Point2::new(-30.0, 0.0), Point2::new(30.0, 0.0)]], &die()).unwrap_err().to_string();
    assert!(e.contains("tabs are stated on an open run"), "{e}");
}
