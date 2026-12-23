//! A punch held by one tab, cut back and forth: the review of flow
//! slice 53c-1 pinned on whole plans - the hold law (B1: a tab in a
//! pocket whose mouth the main cut burns through), the tab law on the
//! main cut (S3, a tab on a slot's wall), each pass's way in the split
//! (S4), and the control's and the wear offset still refused (S4).
//!
//! The wire, gaps and tab sizes below are SYNTHETIC - plausible sizes,
//! from no machine's manual (#290 D4, D10).

use super::super::{plan_split, wire_comp_spans, wire_passes, TabParams, WireSide};
use super::*;
use crate::approach::Compensation;
use crate::cl::Move;

const KR: f64 = 0.165;
const K1: f64 = 0.145;
const K2: f64 = 0.135;
const START: (f64, f64) = (-2.165, -16.0);

fn punch(start: (f64, f64), at: (f64, f64), width: f64) -> WireParams {
    WireParams {
        wire_diameter: 0.25,
        gap: 0.04,
        condition: "C110".into(),
        side: WireSide::Punch,
        start: Some(Point2::new(start.0, start.1)),
        plane_z: -12.0,
        tabs: Some(TabParams { count: Some(1), width: Some(width), at: vec![Point2::new(at.0, at.1)], cutoff: Some(("C120".into(), KR)) }),
        stock: None,
        clearance: 1.0,
        sharp_corners: true,
        overlap: 0.0,
    }
}

fn ring(pts: &[(f64, f64)]) -> [Loop; 1] {
    [Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()]
}

fn rect() -> [Loop; 1] {
    ring(&[(-20.0, -10.0), (20.0, -10.0), (20.0, 10.0), (-20.0, 10.0)])
}

fn two_skims() -> [WirePass; 2] {
    [WirePass { condition: "S21".into(), wire_diameter: 0.25, gap: 0.02, reverse: false }, WirePass { condition: "S31".into(), wire_diameter: 0.25, gap: 0.01, reverse: false }]
}

/// The turn of a move about the rectangle's centre: > 0 counter-clockwise.
fn turn(m: &Move) -> f64 {
    m.from.x * m.to.y - m.from.y * m.to.x
}

fn split(path: &Toolpath, start: (f64, f64)) -> Option<super::super::PlanSplit> {
    plan_split(path, Point2::new(start.0, start.1), 1, 2, WireSide::Punch)
}

/// A punch with a pocket open to the top through a neck `neck` wide
/// (8 x 8 mm, the neck 6 mm long), held by a 2 mm tab on the pocket's
/// floor at X0 Y-4 (review B1).
fn keyhole(neck: f64) -> [Loop; 1] {
    let h = 0.5 * neck;
    ring(&[(-20.0, -10.0), (20.0, -10.0), (20.0, 10.0), (h, 10.0), (h, 4.0), (4.0, 4.0), (4.0, -4.0), (-4.0, -4.0), (-4.0, 4.0), (-h, 4.0), (-h, 10.0), (-20.0, 10.0)])
}

/// Review B1: a tab inside a pocket whose mouth is narrower than four
/// offsets (0.660 mm) holds the punch to a piece the main cut frees from
/// the plate - refused by name, from a start hole outside or inside the
/// pocket; a mouth wide enough leaves the waste joined, and cuts.
#[test]
fn a_tab_in_a_pocket_whose_mouth_the_main_cut_burns_through_is_refused() {
    for start in [(-10.0, 16.0), (-2.0, 0.0)] {
        let p = punch(start, (0.0, -4.0), 2.0);
        // 0.664: 4 um over four offsets, inside the law's 5 um arc
        // tolerance per side - refused, never judged on a hair.
        for neck in [0.34, 0.40, 0.60, 0.65, 0.664] {
            let e = wire_passes(&keyhole(neck), &[], &p, &two_skims()).unwrap_err().to_string();
            assert!(
                e.contains("wire contour: tab 1 at X0.000 Y-4.000 would hold the punch to a piece of waste that the main cut cuts loose from the plate - the kerf (0.3300 mm wide) burns through every link"),
                "neck {neck}: {e}"
            );
            assert!(e.contains("(a pocket mouth or neck under 0.6600 mm, two kerf widths)") && e.ends_with("move the tab to where the profile is wider, where the waste beyond the tab stays joined to the plate"), "{e}");
        }
        let path = wire_passes(&keyhole(0.70), &[], &p, &two_skims()).unwrap();
        assert!(split(&path, start).is_some(), "a 0.70 mm mouth holds");
    }
    // A 0.80 mm mouth holds, but not from a start hole in the mouth: the
    // lead's kerf cuts across the last link.
    let mouth = punch((0.0, 7.0), (0.0, -4.0), 2.0);
    let e = wire_passes(&keyhole(0.80), &[], &mouth, &two_skims()).unwrap_err().to_string();
    assert!(e.contains("wire contour: tab 1 at X0.000 Y-4.000 would hold the punch to a piece of waste that the main cut cuts loose"), "{e}");
    assert!(wire_passes(&keyhole(0.80), &[], &punch((0.0, 16.0), (0.0, -4.0), 2.0), &two_skims()).is_ok(), "from outside");
}

/// Review S3 and S5: the tab law on the main cut - a tab on the wall of
/// a slot 0.650 mm wide is reached by the kerf of the slot's other wall
/// and refused, telling the user to move the tab (no start hole helps);
/// 0.664 mm passes the tab law but not the hold law; 0.700 mm cuts.
#[test]
fn a_tab_on_the_wall_of_a_slot_under_two_kerf_widths_is_refused_by_the_tab_law() {
    let slot = |w: f64| {
        let h = 0.5 * w;
        ring(&[(-20.0, -10.0), (-h, -10.0), (-h, -4.0), (h, -4.0), (h, -10.0), (20.0, -10.0), (20.0, 10.0), (-20.0, 10.0)])
    };
    let p = |w: f64| punch((-10.0, -16.0), (-0.5 * w, -7.0), 4.0);
    let e = wire_passes(&slot(0.65), &[], &p(0.65), &two_skims()).unwrap_err().to_string();
    assert!(e.contains("wire contour: move ") && e.contains(" of the main cut would bring the wire within") && e.contains("of tab 1 near"), "{e}");
    assert!(e.ends_with("move the tab away from that stretch, to where the profile is wider"), "{e}");
    // 0.664: the other wall's kerf passes the tab law by 4 um, but burns
    // the waste past the tab to a hair - the hold law refuses it.
    let e = wire_passes(&slot(0.664), &[], &p(0.664), &two_skims()).unwrap_err().to_string();
    assert!(e.contains("wire contour: tab 1 at X-0.332 Y-7.000 would hold the punch to a piece of waste that the main cut cuts loose"), "{e}");
    let path = wire_passes(&slot(0.70), &[], &p(0.70), &two_skims()).unwrap();
    assert!(split(&path, (-10.0, -16.0)).is_some());
}

/// Review S4: the split carries each pass's way - its profile moves and
/// its turn - and the moves agree: each skim's way starts after its
/// connector, the last skim's ends before the climb; each way turns one
/// way only. The skims' notes say the same turns. Delta read D1: a main
/// cut from a start hole not beside the tab states its run out to the
/// near edge (the other way round, from move 1), then its way from
/// there (back along the run out's kerf and on round); every move after
/// the lead stands in one of them.
#[test]
fn the_split_carries_each_passs_way_and_the_moves_agree() {
    for (start, retrace) in [(START, false), ((-26.0, 3.0), true)] {
        let path = wire_passes(&rect(), &[], &punch(start, (0.0, -10.0), 4.0), &two_skims()).unwrap();
        let s = split(&path, start).unwrap();
        let ccw: Vec<bool> = s.ways.iter().map(|w| w.ccw).collect();
        assert_eq!(ccw, [false, true, false], "clockwise, back, forth");
        assert_eq!(s.ways[0].profile.start > 1, retrace, "the main cut's way after its run out");
        assert_eq!(s.ways[0].profile.end, s.skims[0].start);
        match &s.run_out {
            Some(r) => {
                assert!(retrace);
                assert_eq!((r.profile.start, r.profile.end), (1, s.ways[0].profile.start), "the run out from the lead's foot to the way");
                assert!(r.ccw, "the run out goes the other way round: {r:?}");
                assert!(path.moves[r.profile.clone()].iter().all(|v| turn(v) > 0.0), "{r:?}");
                // It reaches the near edge of the tab (X-2, at the rough offset).
                let end = path.moves[r.profile.end - 1].to;
                assert!((end.x + 2.165).abs() < 1e-6 && (end.y + 10.165).abs() < 1e-6, "{end:?}");
            }
            None => assert!(!retrace && s.ways[0].profile.start == 1, "no run out from a start hole beside the tab"),
        }
        assert_eq!(s.ways[1].profile, s.skims[0].start + 1..s.skims[0].end);
        assert_eq!(s.ways[2].profile, s.skims[1].start + 1..s.skims[1].end - 1, "the climb is not profile");
        for w in &s.ways {
            assert!(path.moves[w.profile.clone()].iter().all(|v| (turn(v) > 0.0) == w.ccw), "{w:?}");
        }
        for (j, way) in [(1, "counter-clockwise"), (2, "clockwise")] {
            let note = path.notes.iter().find(|n| n.starts_with(&format!("wire EDM: skim {j} - "))).expect("the skim's note");
            assert!(note.ends_with(&format!("cut {way} from one edge of the tab to the other, the other way from the pass before")), "{note}");
        }
        // A note without the ways (slice 53c-1) reads None: regenerate.
        let mut old = path.clone();
        for n in &mut old.notes {
            if let Some(cut) = n.find("; one way: ") {
                n.truncate(cut);
            }
        }
        assert_eq!(split(&old, start), None);
        // D1: a main cut that leaves its run out unstated reads None.
        if retrace {
            let mut silent = path.clone();
            for n in &mut silent.notes {
                if let (Some(a), Some(b)) = (n.find("the main cut's run out"), n.find(", the main cut ")) {
                    n.replace_range(a..b + 2, "");
                }
            }
            assert_ne!(silent.notes, path.notes, "the run out was in the note");
            assert_eq!(split(&silent, start), None);
        }
    }
}

/// Review S4: until a post reads the ways, the control's offset and the
/// wear offset are refused on a punch cut back and forth.
#[test]
fn control_and_wear_compensation_stay_refused_on_a_punch_cut_back_and_forth() {
    let path = wire_passes(&rect(), &[], &punch(START, (0.0, -10.0), 4.0), &two_skims()).unwrap();
    for mode in [Compensation::Control, Compensation::Wear] {
        let mut p = path.clone();
        let e = wire_comp_spans(&mut p, WireSide::Punch, mode, &[KR, K1, K2]).unwrap_err().to_string();
        assert!(e.contains(&format!("{} compensation", mode.label())), "{e}");
        assert!(p.comps.is_empty(), "no span is recorded");
    }
}
