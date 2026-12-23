//! A punch held by one tab, its passes cut back and forth (#538 x
//! #539, flow slice 53c-1): the owner's sketch case, one direction per
//! pass, the start hole anywhere, the connectors and their owners, the
//! tab law, the pass marks, and every refusal by name. The punch tests
//! of slice 53a moved here, refitted to one tab.
//!
//! The wire, gaps and tab sizes below are SYNTHETIC - plausible sizes,
//! from no machine's manual (#290 D4, D10).

use super::laws::{kerf_moves, tab_clear};
use super::*;
use crate::cl::{Move, MoveKind};

const WIRE: f64 = 0.25;
/// The rough pass's and the tab cut's offset (gap 0.04).
const KR: f64 = 0.165;
/// The two skims' offsets (gaps 0.02 and 0.01).
const K1: f64 = 0.145;
const K2: f64 = 0.135;
const W: f64 = 4.0;
/// The sketch's start hole: beside the tab, below its left edge.
const START: (f64, f64) = (-2.165, -16.0);

fn punch(start: (f64, f64), at: &[(f64, f64)]) -> WireParams {
    WireParams {
        wire_diameter: WIRE,
        gap: 0.04,
        condition: "C110".into(),
        side: WireSide::Punch,
        start: Some(Point2::new(start.0, start.1)),
        plane_z: -12.0,
        tabs: Some(TabParams {
            count: Some(at.len() as u32),
            width: Some(W),
            at: at.iter().map(|&(x, y)| Point2::new(x, y)).collect(),
            cutoff: Some(("C120".into(), KR)),
        }),
        stock: None,
        clearance: 1.0,
        sharp_corners: false,
        overlap: 0.0,
    }
}

/// The sketch: one tab of 4 mm mid-bottom, the start hole beside it.
fn sketch() -> WireParams {
    punch(START, &[(0.0, -10.0)])
}

fn rect() -> [Loop; 1] {
    [Loop::new(vec![Point2::new(-20.0, -10.0), Point2::new(20.0, -10.0), Point2::new(20.0, 10.0), Point2::new(-20.0, 10.0)]).unwrap()]
}

fn skim(id: &str, gap: f64, reverse: bool) -> WirePass {
    WirePass { condition: id.into(), wire_diameter: WIRE, gap, reverse }
}

fn two_skims() -> [WirePass; 2] {
    [skim("S21", 0.02, false), skim("S31", 0.01, false)]
}

fn near(p: Point3, x: f64, y: f64) -> bool {
    (p.x - x).hypot(p.y - y) < 1e-6
}

/// The turn of a move about the rectangle's centre: > 0 counter-clockwise.
fn turn(m: &Move) -> f64 {
    m.from.x * m.to.y - m.from.y * m.to.x
}

fn len(m: &Move) -> f64 {
    (m.to.x - m.from.x).hypot(m.to.y - m.from.y)
}

fn split(path: &Toolpath, start: (f64, f64), skims: usize) -> PlanSplit {
    plan_split(path, Point2::new(start.0, start.1), 1, skims, WireSide::Punch).expect("a punch's pass marks")
}

/// Test 1, the owner's sketch: the rough clockwise round to the tab's
/// right edge, skim 1 back to its left edge, skim 2 forward to its right
/// edge, the connector up to the rough line, the tab cut right to left
/// - one move, last; no return to the start hole; the marks agree.
#[test]
fn a_punch_keeps_its_tab_through_every_pass_and_cuts_it_last_back_and_forth() {
    let path = wire_passes(&rect(), &[], &sketch(), &two_skims()).unwrap();
    let s = split(&path, START, 2);
    let m = &path.moves;
    for (i, v) in m.iter().enumerate() {
        let pass = if i < s.skims[0].start { "main" } else if i < s.skims[1].start { "skim 1" } else if i < s.cutoff.start { "skim 2" } else { "tab cut" };
        eprintln!("{i:3} {pass:8} X{:.3} Y{:.3} -> X{:.3} Y{:.3}", v.from.x, v.from.y, v.to.x, v.to.y);
    }
    assert!(near(m[0].from, START.0, START.1) && near(m[0].to, -2.165, -10.165), "the lead to the tab's left edge");
    assert!(near(m[s.skims[0].start - 1].to, 2.165, -10.165), "the rough ends at the right edge");
    let (a, b) = (&m[s.skims[0].clone()], &m[s.skims[1].clone()]);
    assert!(near(a[0].to, 2.145, -10.145) && near(a[a.len() - 1].to, -2.145, -10.145), "skim 1: right edge to left edge");
    assert!(near(b[0].to, -2.135, -10.135) && near(b[b.len() - 2].to, 2.135, -10.135), "skim 2: left edge to right edge");
    assert!(near(b[b.len() - 1].to, 2.165, -10.165), "the connector up to the rough line");
    assert_eq!(s.cutoff, m.len() - 1..m.len(), "the tab cut is one move, last");
    let cut = m[s.cutoff.start];
    assert!(near(cut.from, 2.165, -10.165) && near(cut.to, -2.165, -10.165), "the tab cut right to left on the rough line");
    assert!(m.iter().skip(1).all(|v| !near(v.to, START.0, START.1)), "no return to the start hole");
    let said = path.notes.join("\n");
    let marks = format!("{PASS_NOTE}{} (skim 1), {} (skim 2), {} (the tab cut)", s.skims[0].start, s.skims[1].start, s.cutoff.start);
    assert!(said.contains(&marks), "{said}");
    assert!(said.contains("the tab cut comes last, after skim 2, with condition C120"), "{said}");
    // S1: the tab and the last skim's offset past each edge, no height.
    assert!(said.contains("a small mark stays at the tab, about 4.270 mm wide; its height depends on the last pass") && !said.contains("proud"), "{said}");
    assert!(said.contains("the main cut clockwise round to the tab's other edge"), "{said}");
    assert!(said.contains("1 tab of 4.000 mm at X0.000 Y-10.000 (a gap of 4.330 mm in the wire path) holds the punch through every pass"), "{said}");
}

/// Test 2 and 4: every pass walks one way only - the rough clockwise
/// (no retrace from a start hole beside the tab), skim 1
/// counter-clockwise, skim 2 clockwise; the connectors excepted.
#[test]
fn every_pass_walks_one_way_only() {
    let path = wire_passes(&rect(), &[], &sketch(), &two_skims()).unwrap();
    let s = split(&path, START, 2);
    let m = &path.moves;
    assert!(m[1..s.skims[0].start].iter().all(|v| turn(v) < 0.0), "the rough, clockwise, no retrace");
    assert!(m[s.skims[0].start + 1..s.skims[0].end].iter().all(|v| turn(v) > 0.0), "skim 1, counter-clockwise");
    assert!(m[s.skims[1].start + 1..s.skims[1].end - 1].iter().all(|v| turn(v) < 0.0), "skim 2, clockwise");
}

/// Test 3: a start hole mid-side retraces the shorter arc to the tab
/// on the rough ring only, then cuts round to the far edge; a start
/// hole as far from both edges gives the same path every time.
#[test]
fn a_start_hole_mid_side_retraces_the_shorter_arc_on_the_rough_ring_only() {
    let start = (-26.0, 3.0);
    let path = wire_passes(&rect(), &[], &punch(start, &[(0.0, -10.0)]), &two_skims()).unwrap();
    let s = split(&path, start, 2);
    let main = &path.moves[1..s.skims[0].start];
    let on_rough = |p: Point3| ((p.x.abs() - 20.165).abs() < 1e-6 && p.y.abs() <= 10.165 + 1e-6) || ((p.y.abs() - 10.165).abs() < 1e-6 && p.x.abs() <= 20.165 + 1e-6);
    assert!(main.iter().all(|v| on_rough(v.from) && on_rough(v.to)), "the main cut stays on the rough ring");
    // Out to the left edge (13.165 down + 18 along) and back, counter-clockwise first.
    let ccw: f64 = main.iter().filter(|v| turn(v) > 0.0).map(len).sum();
    assert!((ccw - 31.165).abs() < 1e-6, "the retrace out-leg is the shorter arc: {ccw}");
    assert!(main.iter().any(|v| near(v.to, -2.165, -10.165)), "the retrace reaches the near edge");
    assert!(near(main[main.len() - 1].to, 2.165, -10.165), "the rough ends at the far edge");
    let said = path.notes.join("\n");
    assert!(said.contains("first to the tab's nearer edge and back along its own kerf, then clockwise round"), "{said}");
    // A tie: straight above the tab, as far from both edges.
    let top = punch((0.0, 16.0), &[(0.0, -10.0)]);
    let one = wire_passes(&rect(), &[], &top, &two_skims()).unwrap();
    assert_eq!(one, wire_passes(&rect(), &[], &top, &two_skims()).unwrap());
    let s = split(&one, (0.0, 16.0), 2);
    let ccw: f64 = one.moves[1..s.skims[0].start].iter().filter(|v| turn(v) > 0.0).map(len).sum();
    // The tie goes to the tab's high edge first, always (Q-b): out
    // clockwise to it, back and round counter-clockwise.
    assert!((ccw - (58.495 * 2.0)).abs() < 1e-6, "{ccw}");
}

/// Test 5: an odd skim count cuts the tab left to right, an even one
/// right to left (the sketch's rough ends at the right edge).
#[test]
fn the_tab_cut_direction_follows_the_skim_count() {
    let three = [skim("S11", 0.03, false), skim("S21", 0.02, false), skim("S31", 0.01, false)];
    for (skims, left_to_right) in [(&three[..1], true), (&three[1..], false), (&three[..], true)] {
        let path = wire_passes(&rect(), &[], &sketch(), skims).unwrap();
        let s = split(&path, START, skims.len());
        let cut = path.moves[s.cutoff.start];
        assert_eq!(cut.to.x > cut.from.x, left_to_right, "{} skim(s)", skims.len());
        assert!((cut.from.y + 10.165).abs() < 1e-6 && (cut.to.y + 10.165).abs() < 1e-6, "on the rough line");
    }
}

/// Test 6: each connector is one 45 degree move of sqrt2 times the
/// offset step, cut under the smaller offset; judged under the larger
/// (the rough's, for the connector up into the tab cut) it would bring
/// the kerf into the punch.
#[test]
fn the_connectors_are_short_diagonals_owned_by_the_smaller_offset() {
    let path = wire_passes(&rect(), &[], &sketch(), &two_skims()).unwrap();
    let s = split(&path, START, 2);
    let m = &path.moves;
    let up = m[s.cutoff.start - 1];
    for (v, dk) in [(m[s.skims[0].start], KR - K1), (m[s.skims[1].start], K1 - K2), (up, KR - K2)] {
        let (dx, dy) = ((v.to.x - v.from.x).abs(), (v.to.y - v.from.y).abs());
        assert!((dx - dk).abs() < 1e-9 && (dy - dk).abs() < 1e-9, "a 45 degree step of {dk}: {dx} {dy}");
    }
    let given = [Point2::new(-20.0, -10.0), Point2::new(20.0, -10.0), Point2::new(20.0, 10.0), Point2::new(-20.0, 10.0)];
    assert!(kerf_moves(&[up], 0, &given, K2, -12.0).is_ok());
    let e = kerf_moves(&[up], 70, &given, KR, -12.0).unwrap_err().to_string();
    assert!(e.contains("move 70 would bring the wire within 0.1350 mm of the profile"), "{e}");
}

/// Test 7: the tab law - a start hole straight in front of the tab
/// brings the lead's kerf onto it; the law reads a kerf offset clear of
/// the bridge as clear, and anything nearer as a cut tab.
#[test]
fn a_lead_or_a_move_whose_kerf_reaches_the_tab_is_refused() {
    let e = wire_passes(&rect(), &[], &punch((0.0, -16.0), &[(0.0, -10.0)]), &two_skims()).unwrap_err().to_string();
    assert!(e.contains("the lead from the start hole at X0.000 Y-16.000 would bring the wire within") && e.contains("of tab 1 near"), "{e}");
    assert!(e.contains("so the kerf would cut the tab that holds the punch before its last cut; place the start hole beside the tab"), "{e}");
    let bridge = [Point2::new(-2.0, -10.0), Point2::new(2.0, -10.0), Point2::new(2.0, -10.33), Point2::new(-2.0, -10.33)];
    let feed = |x: f64| Move::new(MoveKind::Feed, Point3::new(x, -16.0, -12.0), Point3::new(x, -10.165, -12.0), None);
    let named = |i: usize| (format!("move {i} of skim 2"), "move the tab");
    assert!(tab_clear(&[feed(-2.165)], &bridge, KR, -12.0, named).is_ok());
    let e = tab_clear(&[feed(-2.1)], &bridge, KR, -12.0, named).unwrap_err().to_string();
    assert!(e.contains("move 0 of skim 2 would bring the wire within 0.1") && e.contains("mm of tab 1 near X-2.100"), "{e}");
    assert!(e.ends_with("before its last cut; move the tab"), "{e}");
    assert!(tab_clear(&[feed(0.0)], &bridge, KR, -12.0, named).is_err(), "through the bridge");
    // S3: the law's tolerance is 10 nm, not more: 20 nm inside the
    // offset is refused, 5 nm passes.
    assert!(tab_clear(&[feed(-2.0 - KR + 2e-5)], &bridge, KR, -12.0, named).is_err(), "20 nm inside");
    assert!(tab_clear(&[feed(-2.0 - KR + 5e-6)], &bridge, KR, -12.0, named).is_ok(), "5 nm inside");
    // S3: a move inside the bridge is on the tab, however far from its
    // edges (here 0.165 mm, more than the offset 0.05).
    let across = Move::new(MoveKind::Feed, Point3::new(-1.0, -10.165, -12.0), Point3::new(1.0, -10.165, -12.0), None);
    assert!(tab_clear(&[across], &bridge, 0.05, -12.0, named).is_err(), "inside the tab");
}

/// Test 8 and 9: two tabs with skims, and a reversed skim, are refused
/// by name (R1, R2); two tabs without skims cut as before.
#[test]
fn two_tabs_or_a_reversed_skim_are_refused_by_name() {
    let two = punch(START, &[(0.0, -10.0), (0.0, 10.0)]);
    let e = wire_passes(&rect(), &[], &two, &two_skims()).unwrap_err().to_string();
    assert!(e.contains("wire contour: a punch held by 2 tabs is stated with 2 skim pass(es) - the passes of a tabbed punch go back and forth"), "{e}");
    assert!(e.ends_with("state one tab, or remove the skims"), "{e}");
    let old = wire_passes(&rect(), &[], &two, &[]).unwrap();
    assert_eq!(old, wire_contour(&rect(), &[], &two).unwrap());
    assert!(plan_split(&old, Point2::new(START.0, START.1), 2, 0, WireSide::Punch).is_some(), "the old return-count reading");
    let e = wire_passes(&rect(), &[], &sketch(), &[skim("S21", 0.02, false), skim("S31", 0.01, true)]).unwrap_err().to_string();
    assert!(e.contains("wire contour: skim 2 (condition S31) is stated reversed on a punch held by a tab - each pass already walks the other way"), "{e}");
    assert!(e.ends_with("clear Reverse on that skim"), "{e}");
}

/// Test 10: a tab that does not stand on a skim's wire path is refused
/// naming the skim.
#[test]
fn a_tab_that_does_not_fit_at_a_skims_offset_is_refused_naming_the_skim() {
    // 4.160 mm off the rough path (within KR + W), 4.180 off skim 1's.
    let far = punch(START, &[(0.0, -10.0 - KR - 4.16)]);
    assert!(wire_contour(&rect(), &[], &far).is_ok(), "the rough pass alone takes it");
    let e = wire_passes(&rect(), &[], &far, &two_skims()).unwrap_err().to_string();
    assert!(e.contains("skim 1 (condition S21) - tab 1 at X0.000 Y-14.325 stands 4.180 mm from the wire path"), "{e}");
}

/// Test 11: the tab cut runs on the rough line - a cut-off condition at
/// another offset, a skim's included, is refused.
#[test]
fn the_tab_cut_offset_must_still_equal_the_main_cut() {
    for (id, k) in [("C9", 0.2), ("S21", K1)] {
        let mut p = sketch();
        if let Some(t) = p.tabs.as_mut() {
            t.cutoff = Some((id.into(), k));
        }
        let e = wire_passes(&rect(), &[], &p, &two_skims()).unwrap_err().to_string();
        assert!(e.contains(&format!("the tab cut-off's condition {id} cuts at a kerf offset of {k:.4} mm")), "{e}");
    }
}

/// Test 12: any pass mark out of its form reads `None` - regenerate.
#[test]
fn a_pass_mark_out_of_form_reads_none() {
    let path = wire_passes(&rect(), &[], &sketch(), &two_skims()).unwrap();
    let at = Point2::new(START.0, START.1);
    let s = split(&path, START, 2);
    let (m1, m2, cut) = (s.skims[0].start, s.skims[1].start, s.cutoff.start);
    let way = |j: usize| (s.ways[j].profile.start, s.ways[j].profile.end - 1);
    let ((a0, b0), (a1, b1), (a2, b2)) = (way(0), way(1), way(2));
    let ways = format!("the main cut clockwise over moves {a0} to {b0}, skim 1 counter-clockwise over moves {a1} to {b1}, skim 2 clockwise over moves {a2} to {b2}");
    let with_ways = |body: String, ways: &str| {
        let mut p = path.clone();
        p.notes.retain(|n| !n.starts_with(PASS_NOTE));
        p.notes.push(format!("{PASS_NOTE}{body}; one way: {ways}"));
        p
    };
    let with = |body: String| with_ways(body, &ways);
    let good = format!("{m1} (skim 1), {m2} (skim 2), {cut} (the tab cut)");
    assert_eq!(plan_split(&with(good.clone()), at, 1, 2, WireSide::Punch), Some(s.clone()));
    // Ways out of their passes, or not alternating (review S4).
    let bad_ways = [
        format!("the main cut clockwise over moves 0 to {b0}, skim 1 counter-clockwise over moves {a1} to {b1}, skim 2 clockwise over moves {a2} to {b2}"),
        format!("the main cut clockwise over moves {a0} to {}, skim 1 counter-clockwise over moves {a1} to {b1}, skim 2 clockwise over moves {a2} to {b2}", b0 - 1),
        format!("the main cut clockwise over moves {a0} to {b0}, skim 1 counter-clockwise over moves {} to {b1}, skim 2 clockwise over moves {a2} to {b2}", a1 + 1),
        format!("the main cut clockwise over moves {a0} to {b0}, skim 1 counter-clockwise over moves {a1} to {b1}, skim 2 clockwise over moves {a2} to {}", b2 + 2),
        format!("the main cut clockwise over moves {a0} to {b0}, skim 1 clockwise over moves {a1} to {b1}, skim 2 clockwise over moves {a2} to {b2}"),
        format!("the main cut clockwise over moves {a0} to {b0}, skim 1 counter-clockwise over moves {a1} to {b1}"),
    ];
    for w in bad_ways {
        assert_eq!(plan_split(&with_ways(good.clone(), &w), at, 1, 2, WireSide::Punch), None, "{w}");
    }
    let bad = [
        format!("{m1} (skim 1), {m2} (skim 2), {m2} (skim 3), {cut} (the tab cut)"),
        format!("{m1} (skim 1), {cut} (the tab cut)"),
        format!("{m2} (skim 1), {m1} (skim 2), {cut} (the tab cut)"),
        format!("0 (skim 1), {m2} (skim 2), {cut} (the tab cut)"),
        format!("{m1} (skim 1), {m2} (skim 2), {} (the tab cut)", cut - 1),
        format!("{m1} (skim 1), {m2} (skim 2), {} (the tab cut)", cut + 1),
        format!("{m1} (skim 2), {m2} (skim 1), {cut} (the tab cut)"),
        format!("{m1} (skim 1), +{m2} (skim 2), {cut} (the tab cut)"),
    ];
    for body in bad {
        assert_eq!(plan_split(&with(body.clone()), at, 1, 2, WireSide::Punch), None, "{body}");
    }
    let mut none = path.clone();
    none.notes.retain(|n| !n.starts_with(PASS_NOTE));
    assert_eq!(plan_split(&none, at, 1, 2, WireSide::Punch), None, "no marks");
    let mut twice = path.clone();
    twice.notes.extend(path.notes.iter().filter(|n| n.starts_with(PASS_NOTE)).cloned().collect::<Vec<_>>());
    assert_eq!(plan_split(&twice, at, 1, 2, WireSide::Punch), None, "two mark notes");
    let mut home = path.clone();
    home.moves[m1 + 2].to = Point3::new(START.0, START.1, -12.0);
    assert_eq!(plan_split(&home, at, 1, 2, WireSide::Punch), None, "a path that returns to the start hole");
    assert_eq!(plan_split(&path, at, 2, 2, WireSide::Punch), None, "two tabs");
    assert_eq!(plan_split(&path, at, 1, 1, WireSide::Punch), None, "another skim count");
    assert_eq!(plan_split(&path, at, 1, 2, WireSide::Die), None, "read as a die");
}

/// Test 14 (#3366): the sharp-corner note is the last skim's, though
/// the tab cut comes after it.
#[test]
fn the_last_skims_sharp_corner_note_stands_on_a_punch_held_by_a_tab() {
    let ell = [Loop::new(vec![
        Point2::new(-20.0, -10.0),
        Point2::new(20.0, -10.0),
        Point2::new(20.0, 0.0),
        Point2::new(0.0, 0.0),
        Point2::new(0.0, 10.0),
        Point2::new(-20.0, 10.0),
    ])
    .unwrap()];
    let p = WireParams { sharp_corners: true, ..sketch() };
    let path = wire_passes(&ell, &[], &p, &two_skims()).unwrap();
    let sharp: Vec<&String> = path.notes.iter().filter(|n| n.starts_with(SHARP_NOTE)).collect();
    assert_eq!(sharp.len(), 1, "{sharp:?}");
    assert!(sharp[0].contains("radius 0.1350 mm") && sharp[0].ends_with("(after the last pass, skim 2)"), "{}", sharp[0]);
    assert!(plan_split(&path, Point2::new(START.0, START.1), 1, 2, WireSide::Punch).is_some());
}

/// Test 15 and R4: an overlap, tabs on an open run, and a start hole
/// whose straight lead would cross the punch stay refused by name.
#[test]
fn an_overlap_an_open_run_or_a_lead_through_the_punch_is_refused() {
    let lapped = WireParams { overlap: 0.5, ..sketch() };
    let e = wire_passes(&rect(), &[], &lapped, &two_skims()).unwrap_err().to_string();
    assert!(e.contains("a closing overlap is stated with tabs"), "{e}");
    let run = [vec![Point2::new(-30.0, 0.0), Point2::new(30.0, 0.0)]];
    let e = wire_passes(&[], &run, &sketch(), &two_skims()).unwrap_err().to_string();
    assert!(e.contains("tabs are stated on an open run"), "{e}");
    // A 0.5 mm plate: from just below the tab, the stretch's nearest
    // point is across the plate.
    let thin = [Loop::new(vec![Point2::new(-20.0, -10.0), Point2::new(20.0, -10.0), Point2::new(20.0, -9.5), Point2::new(-20.0, -9.5)]).unwrap()];
    let e = wire_passes(&thin, &[], &punch((0.0, -10.5), &[(0.0, -10.0)]), &two_skims()).unwrap_err().to_string();
    assert!(
        e.contains("wire contour: the start hole at X0.000 Y-10.500 cannot reach the punch's profile by a straight lead without the kerf entering the punch - place it where a straight line reaches the profile through the waste"),
        "{e}"
    );
}
