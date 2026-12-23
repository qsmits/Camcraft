//! The shuttle's own laws, pinned on hand-laid passes (flow slice 53c-1
//! review, S2, S3, N3): the kerf law of each pass at its own offset, the
//! tab law on every move before the tab cut (lead, main cut, skims and
//! both connectors), each refusal naming the move and what helps; the
//! planned passes' offsets; the pass note's two forms.
//!
//! The wire and gaps below are SYNTHETIC - plausible sizes, from no
//! machine's manual (#290 D4, D10).

use super::super::{TabParams, WireSide};
use super::marks::{self, WAY_SEP};
use super::*;

const KR: f64 = 0.165;
const K1: f64 = 0.145;
const K2: f64 = 0.135;
const Z: f64 = -12.0;

fn given() -> Vec<Point2> {
    vec![Point2::new(-20.0, -10.0), Point2::new(20.0, -10.0), Point2::new(20.0, 10.0), Point2::new(-20.0, 10.0)]
}

/// The bridge of a 4 mm tab mid-bottom at the rough offset.
fn bridge() -> [Point2; 4] {
    [Point2::new(-2.0, -10.0), Point2::new(2.0, -10.0), Point2::new(2.0, -10.33), Point2::new(-2.0, -10.33)]
}

fn pass(pts: &[(f64, f64)], k: f64, who: Who) -> Pass {
    Pass { pts: pts.iter().map(|&(x, y)| Point2::new(x, y)).collect(), k, who, way: 1..pts.len().max(1), ccw: true, run_out: 0..0 }
}

const START: (f64, f64) = (-26.0, 0.0);

fn lay(passes: &[Pass]) -> Result<Shuttled, GenError> {
    lay_passes(Point2::new(START.0, START.1), passes, &given(), &bridge(), Z)
}

/// Hand passes up the left side, far from the tab: each on its own
/// offset; `nudge` replaces pass `i`'s points.
fn left(nudge: Option<(usize, &[(f64, f64)])>) -> Vec<Pass> {
    let mut v = vec![
        pass(&[(-20.165, 0.0), (-20.165, 5.0)], KR, Who::Main(Point2::new(START.0, START.1))),
        pass(&[(-20.145, 5.0), (-20.145, 0.0)], K1, Who::Skim(1, false)),
        pass(&[(-20.135, 0.0), (-20.135, 5.0), (-20.165, 5.0)], K2, Who::Skim(2, true)),
        pass(&[(-20.165, 0.0)], KR, Who::TabCut),
    ];
    if let Some((i, pts)) = nudge {
        v[i].pts = pts.iter().map(|&(x, y)| Point2::new(x, y)).collect();
    }
    v
}

/// Hand passes along the bottom up to the tab.
fn bottom(nudge: Option<(usize, &[(f64, f64)])>) -> Vec<Pass> {
    let mut v = vec![
        pass(&[(-20.165, 0.0), (-20.165, -10.165), (-3.0, -10.165)], KR, Who::Main(Point2::new(START.0, START.1))),
        pass(&[(-3.0, -10.145), (-20.145, -10.145), (-20.145, 0.0)], K1, Who::Skim(1, false)),
        pass(&[(-20.135, 0.0), (-20.135, -10.135), (-3.0, -10.135), (-3.0, -10.165)], K2, Who::Skim(2, true)),
        pass(&[(3.0, -10.165)], KR, Who::TabCut),
    ];
    if let Some((i, pts)) = nudge {
        v[i].pts = pts.iter().map(|&(x, y)| Point2::new(x, y)).collect();
    }
    v
}

fn err(passes: &[Pass]) -> String {
    match lay(passes) {
        Ok(_) => "laid".into(),
        Err(e) => e.to_string(),
    }
}

/// S2: every pass is judged by the kerf law at its own offset - a main
/// cut 0.010 mm inside the rough offset, a skim 0.010 mm inside its own,
/// and a tab cut off the rough line are refused, numbered as in the path.
#[test]
fn each_pass_of_the_shuttle_is_judged_by_the_kerf_law_at_its_own_offset() {
    assert!(lay(&left(None)).is_ok(), "{}", err(&left(None)));
    assert!(lay(&bottom(None)).is_ok(), "{}", err(&bottom(None)));
    for (nudge, at) in [
        ((0, &[(-20.165, 0.0), (-20.155, 5.0)][..]), "move 1 would bring the wire within"),
        ((2, &[(-20.135, 0.0), (-20.125, 5.0), (-20.165, 5.0)][..]), "move 5 would bring the wire within"),
        ((3, &[(-20.150, 0.0)][..]), "move 7 would bring the wire within"),
    ] {
        let e = err(&left(Some(nudge)));
        assert!(e.contains(at) && e.contains("of the profile"), "{e}");
        assert!(e.ends_with("so the kerf would burn into the product; move the start hole or the tab, and generate again"), "{e}");
    }
}

/// A nudged pass: its index, its points, the move the law names.
type Case = (usize, &'static [(f64, f64)], &'static str);

/// S3, S5: the tab law holds on every move before the tab cut - the
/// main cut, a skim's move, the connector into a skim and the connector
/// into the tab cut - each named, each told to move the tab.
#[test]
fn every_move_before_the_tab_cut_is_judged_by_the_tab_law() {
    let cases: [Case; 4] = [
        (0, &[(-20.165, 0.0), (-20.165, -10.165), (-2.1, -10.165)], "move 2 of the main cut"),
        (1, &[(-3.0, -10.145), (-2.1, -10.145), (-20.145, -10.145), (-20.145, 0.0)], "move 1 of skim 1"),
        (1, &[(-2.1, -10.145), (-20.145, -10.145), (-20.145, 0.0)], "the connector into skim 1"),
        (2, &[(-20.135, 0.0), (-20.135, -10.135), (-2.3, -10.135), (-2.1, -10.165)], "the connector into the tab cut"),
    ];
    for (i, pts, who) in cases {
        let e = err(&bottom(Some((i, pts))));
        assert!(e.contains(&format!("wire contour: {who} would bring the wire within")) && e.contains("mm of tab 1 near"), "{who}: {e}");
        assert!(e.ends_with("so the kerf would cut the tab that holds the punch before its last cut; move the tab away from that stretch, to where the profile is wider"), "{e}");
    }
}

fn sketch_plan() -> Plan {
    let rect = [Loop::new(given()).unwrap()];
    let rough = WireParams {
        wire_diameter: 0.25,
        gap: 0.04,
        condition: "C110".into(),
        side: WireSide::Punch,
        start: Some(Point2::new(-2.165, -16.0)),
        plane_z: Z,
        tabs: Some(TabParams { count: Some(1), width: Some(4.0), at: vec![Point2::new(0.0, -10.0)], cutoff: Some(("C120".into(), KR)) }),
        stock: None,
        clearance: 1.0,
        sharp_corners: false,
        overlap: 0.0,
    };
    let skims = [WirePass { condition: "S21".into(), wire_diameter: 0.25, gap: 0.02, reverse: false }, WirePass { condition: "S31".into(), wire_diameter: 0.25, gap: 0.01, reverse: false }];
    let l = lay_out(&rect, &[], &rough).unwrap();
    plan(&l, &rect, &[], &rough, &skims, Point2::new(0.0, -10.0), 4.0).unwrap()
}

/// S2 (the tab cut's own offset): the plan gives each pass its own
/// offset - the main cut and the tab cut the rough's, each skim its
/// own - and its way: one way, alternating, the last skim's way short
/// of its climb.
#[test]
fn the_plan_gives_each_pass_its_own_offset_and_way() {
    let pl = sketch_plan();
    let ks: Vec<f64> = pl.passes.iter().map(|p| p.k).collect();
    assert_eq!(ks, [KR, K1, K2, KR]);
    assert!(matches!(pl.passes[0].who, Who::Main(_)) && matches!(pl.passes[3].who, Who::TabCut));
    assert!(matches!(pl.passes[1].who, Who::Skim(1, false)) && matches!(pl.passes[2].who, Who::Skim(2, true)));
    let ccw: Vec<bool> = pl.passes.iter().take(3).map(|p| p.ccw).collect();
    assert_eq!(ccw, [false, true, false], "clockwise, back, forth");
    assert_eq!(pl.passes[1].way, 1..pl.passes[1].pts.len());
    assert_eq!(pl.passes[2].way, 1..pl.passes[2].pts.len() - 1, "the climb is not profile");
    assert!(pl.passes[3].way.is_empty());
    assert!(pl.passes.iter().all(|p| p.run_out.is_empty()), "a start hole beside the tab: no run out");
}

/// S4: the note carries the marks and the ways; a note of slice 53c-1
/// without the ways still reads its marks, but has no ways to read.
#[test]
fn the_pass_note_carries_the_marks_and_the_ways_and_reads_both_forms() {
    let ways = [PassWay { profile: 1..58, ccw: false }, PassWay { profile: 59..64, ccw: true }, PassWay { profile: 65..70, ccw: false }];
    let note = marks::note(&[58, 64, 71], None, &ways);
    assert_eq!(
        note,
        format!("{PASS_NOTE}58 (skim 1), 64 (skim 2), 71 (the tab cut){WAY_SEP}the main cut clockwise over moves 1 to 57, skim 1 counter-clockwise over moves 59 to 63, skim 2 clockwise over moves 65 to 69")
    );
    let with = |n: &str| Toolpath { notes: vec![n.to_owned()], ..Toolpath::default() };
    assert_eq!(marks::marks(&with(&note)), Some(vec![58, 64, 71]));
    assert_eq!(marks::ways(&with(&note)), Some((None, ways.to_vec())));
    // D1: the main cut's run out from the lead's foot to the near edge,
    // the other way round, stands first.
    let run_out = PassWay { profile: 1..9, ccw: true };
    let main = [PassWay { profile: 9..58, ccw: false }, ways[1].clone(), ways[2].clone()];
    let note = marks::note(&[58, 64, 71], Some(&run_out), &main);
    assert!(
        note.ends_with(&format!("{WAY_SEP}the main cut's run out counter-clockwise over moves 1 to 8, the main cut clockwise over moves 9 to 57, skim 1 counter-clockwise over moves 59 to 63, skim 2 clockwise over moves 65 to 69")),
        "{note}"
    );
    assert_eq!(marks::ways(&with(&note)), Some((Some(run_out), main.to_vec())));
    let old = format!("{PASS_NOTE}58 (skim 1), 64 (skim 2), 71 (the tab cut)");
    assert_eq!(marks::marks(&with(&old)), Some(vec![58, 64, 71]), "the old form's marks");
    assert_eq!(marks::ways(&with(&old)), None, "the old form has no ways");
    for bad in [
        "the main cut sideways over moves 1 to 57",
        "the main cut clockwise over moves 9 to 1",
        "skim 1 clockwise over moves 1 to 57",
        "the main cut clockwise over moves +1 to 57",
        "the main cut clockwise over moves 1 to",
        "the main cut's run out over moves 1 to 8, the main cut clockwise over moves 9 to 57",
        "the main cut clockwise over moves 9 to 57, the main cut's run out counter-clockwise over moves 1 to 8",
    ] {
        assert_eq!(marks::ways(&with(&format!("{old}{WAY_SEP}{bad}"))), None, "{bad}");
    }
}
