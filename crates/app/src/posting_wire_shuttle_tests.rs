//! Flow slice 53c-2: the one section of a punch cut back and forth from
//! one tab, on a hand-built path - each skim's condition right before
//! its first move, the tab cut's mark and condition right before the tab
//! cut, and a program whose moves do not match the path refused (R7).
//! Provenance: our own tests over synthetic records.

use super::*;
use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geometry::Point3;
use crate::operation::WireSkim;
use crate::wire_edm::PassWay;
use std::ops::Range;

/// Five feed moves: the main cut (moves 0-1), skim 1 (2), skim 2 (3),
/// the tab cut (4).
fn path() -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 0.0));
    for x in 1..=5 {
        b.push(MoveKind::Feed, Point3::new(f64::from(x), 0.0, 0.0), None);
    }
    b.finish()
}

fn plan(skims: Vec<Range<usize>>) -> PlanSplit {
    PlanSplit { cutoff: 4..5, skims, ways: ways(), run_out: None }
}

/// The ways the motion plan reads for this path: the main cut, then each
/// skim, back and forth (the post reads none of them: the path is the
/// wire centre, so the turn is in the coordinates).
fn ways() -> Vec<PassWay> {
    vec![PassWay { profile: 0..2, ccw: false }, PassWay { profile: 2..3, ccw: true }, PassWay { profile: 3..4, ccw: false }]
}

fn op() -> WireContourOp {
    WireContourOp {
        overlap: 0.0,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: crate::operation::Height::fixed(12.0),
        bottom_z: crate::operation::Height::fixed(0.0),
        condition: "C110".into(),
        side: crate::operation::WireSide::Punch,
        picks: crate::path_picks::PathPicks::default(),
        tabs: Some(tabs()),
        capture: false,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        taper_deg: 0.0,
        four_axis: None,
        burnout: None,
        clearance: crate::operation::DEFAULT_CLEARANCE,
        skims: ["S21", "S31"].iter().map(|c| WireSkim { condition: (*c).into(), reverse: false }).collect(),
        sharp_corners: false,
    }
}

fn tabs() -> WireTabs {
    WireTabs { cutoff_condition: "C120".into(), ..WireTabs::default() }
}

fn dumped(t: &Toolpath, d: &Dump<'_>, cond: &str) -> Result<Vec<cnc::Record>, String> {
    let mut r = crate::post::dump(t, d);
    r.insert(0, cnc::Record::Param { name: "EdmCondition".into(), value: json!(cond) });
    Ok(r)
}

/// What stands right before each feed move: the params since the last move.
fn before_moves(records: &[cnc::Record]) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut since = Vec::new();
    for r in records {
        match r {
            cnc::Record::Param { name, value } => since.push(format!("{name}={}", value.as_str().unwrap_or_default())),
            cnc::Record::Move(m) if m.kind != MoveKind::Rapid => out.push(std::mem::take(&mut since)),
            _ => {}
        }
    }
    out
}

#[test]
fn each_pass_is_announced_right_before_its_own_first_move() {
    let d = Dump::default();
    let records = shuttle(&path(), &plan(vec![2..3, 3..4]), &op(), &tabs(), ("Punch1", &d), &dumped).expect("one section");
    let at = before_moves(&records);
    assert_eq!(at.len(), 5, "{at:?}");
    assert!(at[1].is_empty(), "the main cut runs on: {at:?}");
    assert_eq!(at[2], vec!["EdmCondition=S21".to_owned()]);
    assert_eq!(at[3], vec!["EdmCondition=S31".to_owned()]);
    assert_eq!(at[4], vec!["WirePass=tab cut".to_owned(), "EdmCondition=C120".to_owned()], "the stop's mark, then the tab cut's condition");
    let sections = records.iter().filter(|r| matches!(r, cnc::Record::Section { begin: true })).count();
    assert_eq!(sections, 1, "one section, the wire threaded once");
}

#[test]
fn a_program_whose_moves_do_not_match_the_path_is_refused() {
    let d = Dump::default();
    let short = |t: &Toolpath, d: &Dump<'_>, c: &str| {
        let mut r = dumped(t, d, c)?;
        let last = r.iter().rposition(|r| matches!(r, cnc::Record::Move(_))).unwrap_or(0);
        r.remove(last);
        Ok(r)
    };
    let e = shuttle(&path(), &plan(vec![2..3, 3..4]), &op(), &tabs(), ("Punch1", &d), &short).expect_err("R7");
    assert!(e.contains("Punch1: the wire path's 5 moves and its program's 4 do not agree - regenerate it"), "{e}");
    // A plan that does not state the cut's two skims, or a tab cut of
    // more than one move, reads regenerate too.
    let e = shuttle(&path(), &plan(std::iter::once(2..4).collect()), &op(), &tabs(), ("Punch1", &d), &dumped).expect_err("one skim range");
    assert!(e.contains("regenerate"), "{e}");
    let wide = PlanSplit { cutoff: 3..5, skims: vec![1..2, 2..3], ways: ways(), run_out: None };
    assert!(shuttle(&path(), &wide, &op(), &tabs(), ("Punch1", &d), &dumped).is_err());
}
