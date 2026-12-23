//! #8351: a lathe operation starts and ends in front of the bar, as moves
//! of its own path. The rapid between two operations then never goes past
//! the bar, and every check reads the way in and the way out: stock, part,
//! standing and turning steel, travel. What no path holds - the rapid from
//! one operation to the next - is judged at the post as the whole rectangle,
//! and the swing of the turret is named as not checked. #8352: a boring
//! bar's head and shank are read on every move.
//!
//! Gate map (M4.4): covers camcraft_motion::turning (ends, start_exit),
//! camcraft_app::operation (generate, turning_stock, turning_pick_steel),
//! camcraft_app::posting (lathe_links, nose).
//! Lane shape (M4.4): all tests here run in seconds.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, History, ImportModel, SetFixtureFixed, TagFixture};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Mesh, Point3};
use camcraft_app::operation::{Height, OpParams, OpStatus};
use camcraft_app::posting;
use camcraft_app::verify::Warning;

use super::common::bore::*;
use super::turning_cut_way::{doc, finish, h, motion, orient, post, run, step, INSERT, ZERO};

/// The free end of the stock of `doc`.
const BAR_TOP: f64 = ZERO + 2.0;

/// Diameter 40 with a groove of 4 mm at Z 10 to 14 and a hole in its front.
fn grooved() -> Mesh {
    revolve(&[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (16.0, 10.0), (16.0, 14.0), (20.0, 14.0), (20.0, ZERO), (2.2, ZERO), (2.2, 30.0), (0.0, 30.0)])
}

/// A big front end that a left-hand tool climbs, with a hole in it.
fn big_front() -> Mesh {
    revolve(&[(0.0, 0.0), (15.0, 0.0), (15.0, 20.0), (20.0, 20.0), (20.0, ZERO), (2.2, ZERO), (2.2, 30.0), (0.0, 30.0)])
}

fn groove(clearance: f64) -> OpParams {
    OpParams::GrooveFinish {
        tolerance: 0.05, clearance_z: h(clearance), top_z: h(14.0), bottom_z: h(10.0), feed: 150.0, plunge_feed: 60.0, picks: Default::default(),
    }
}

fn drill() -> OpParams {
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 2.2, entry_z: ZERO, floor_z: 30.0, through: false, stepped: false };
    OpParams::Drill {
        break_through: None, break_through_from: Default::default(), deep_peck: None, clearance_z: h(50.0), retract_z: None, top_z: h(BAR_TOP), bottom_z: None,
        cycle: CycleChoice::Auto, peck: 0.0, dwell: 0.0, feed: 120.0, plunge_feed: 80.0, holes: vec![hole], cross: vec![], picks: Default::default(),
    }
}

/// A steel block from `lo` to `hi` in the setup, standing or turning.
fn steel(world: &World, history: &mut History, lo: [f64; 3], hi: [f64; 3], stands: bool) {
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    history.execute(world, ImportModel::from_mesh("stop", cube(p(lo), p(hi))));
    history.execute(world, TagFixture::new(world, "stop", None).expect("a fixture"));
    if stands {
        history.execute(world, SetFixtureFixed::new(world, "stop", true).expect("it stands"));
    }
}

/// Every end of a path stands in front of the bar with `below` of edge past
/// the point toward the chuck, and its first move is a rapid.
fn in_front(world: &World, op: &str, below: f64) {
    let t = cache(world, op).expect("cached").path;
    let (first, last) = (t.moves[0], t.moves[t.moves.len() - 1]);
    assert_eq!((first.kind, last.kind), (MoveKind::Rapid, MoveKind::Rapid), "{op}");
    for (what, z) in [("starts", first.to.z), ("ends", last.to.z)] {
        assert!(z - below >= BAR_TOP + 0.99, "{op} {what} at Z {z}, {below} of edge under it, beside a bar that ends at Z {BAR_TOP}");
    }
    assert!(t.is_chained(), "{op}");
}

#[test]
fn every_lathe_operation_starts_and_ends_in_front_of_the_bar() {
    // Clearance 25 is under the bar's end at 42: beside it. The blade is
    // read with its whole width whichever corner it is touched off on.
    for (clearance, q) in [(67.0, 2), (25.0, 2), (25.0, 1)] {
        let (world, mut history) = doc(grooved(), -2.0);
        add_tool(&world, &mut history, "GT-0300");
        orient(&world, &mut history, "GT-0300", q);
        run(&world, &mut history, "G1", "GT-0300", groove(clearance)).expect("grooves");
        in_front(&world, "G1", 1.5);
    }
    let (world, mut history) = doc(big_front(), -2.0);
    orient(&world, &mut history, INSERT, 1);
    run(&world, &mut history, "F1", INSERT, finish()).expect("a left-hand pass");
    in_front(&world, "F1", 0.8);
    add_tool(&world, &mut history, "DR-0400");
    run(&world, &mut history, "D1", "DR-0400", drill()).expect("drills");
    in_front(&world, "D1", 0.0);
}

/// Each rapid that changes X runs in front of the bar, or straight out of
/// the cut; the program's Z0 is the front face, the bar ends at Z2.
fn no_rapid_across_the_bar(text: &str) {
    for w in motion(text).windows(2).filter(|w| w[1].0 == "G00" && w[1].1 != w[0].1) {
        let straight_out = w[0].2 == w[1].2 && w[1].1 > w[0].1;
        assert!(straight_out || w[0].2.min(w[1].2) >= 2.0, "{w:?}\n{text}");
    }
}

#[test]
fn a_groove_and_a_drill_post_with_no_rapid_across_the_bar() {
    // Both orders: the drill starts on the axis after the groove, and the
    // groove starts beside the bar after the drill.
    for (a, b) in [("G1", "D2"), ("D1", "G2")] {
        let (world, mut history) = doc(grooved(), -2.0);
        add_tool(&world, &mut history, "GT-0200");
        add_tool(&world, &mut history, "DR-0400");
        for name in [a, b] {
            let (tool, params) = if name.starts_with('G') { ("GT-0200", groove(25.0)) } else { ("DR-0400", drill()) };
            run(&world, &mut history, name, tool, params).expect("generates");
        }
        no_rapid_across_the_bar(&post(&world, "groove-drill").expect("posts"));
    }
}

#[test]
fn a_left_hand_pass_after_a_drill_posts_with_no_rapid_across_the_bar() {
    let (world, mut history) = doc(big_front(), -2.0);
    add_tool(&world, &mut history, "DR-0400");
    orient(&world, &mut history, INSERT, 1);
    run(&world, &mut history, "D1", "DR-0400", drill()).expect("drills");
    run(&world, &mut history, "F2", INSERT, finish()).expect("generates");
    no_rapid_across_the_bar(&post(&world, "left-drill").expect("posts"));
}

#[test]
fn steel_beside_the_way_in_is_struck_whatever_side_it_turns_on() {
    // Turning steel on the far side of the spindle, over the clearance
    // height of the groove and under the front of the bar.
    let (world, mut history) = doc(grooved(), -2.0);
    add_tool(&world, &mut history, "GT-0200");
    steel(&world, &mut history, [-1.0, -26.0, 35.0], [1.0, -24.0, 36.0], false);
    run(&world, &mut history, "G1", "GT-0200", groove(25.0)).expect("generates");
    let e = post(&world, "way-in").expect_err("the way in through turning steel posted");
    assert!(e.contains("post blocked") && e.contains("G1") && e.contains("stop"), "{e}");
}

#[test]
fn the_rapid_between_two_operations_is_judged_as_a_rectangle() {
    // A stop that neither path meets: the insert stays outside radius 18,
    // the drill inside radius 4. Between them the control may pass it.
    let program = |with: bool| {
        let (world, mut history) = doc(big_front(), -2.0);
        add_tool(&world, &mut history, "DR-0400");
        orient(&world, &mut history, INSERT, 1);
        run(&world, &mut history, "F1", INSERT, finish()).expect("generates");
        run(&world, &mut history, "F2", "DR-0400", drill()).expect("drills");
        if with {
            steel(&world, &mut history, [-1.0, 8.0, 55.0], [1.0, 9.0, 56.0], true);
        }
        for op in ["F1", "F2"] {
            assert_eq!(status(&world, op), OpStatus::Ok);
        }
        post(&world, "link")
    };
    program(false).expect("nothing stands there");
    let e = program(true).expect_err("a stop on the way posted");
    assert!(e.contains("F1 to F2") && e.contains("rapid between them") && e.contains("stop"), "{e}");
}

#[test]
fn a_program_with_a_tool_change_says_once_that_the_turret_was_not_checked() {
    let (world, mut history) = doc(grooved(), -2.0);
    add_tool(&world, &mut history, "GT-0200");
    add_tool(&world, &mut history, "DR-0400");
    run(&world, &mut history, "D1", "DR-0400", drill()).expect("drills");
    let line = || posting::verification_report(&world).not_judged.unwrap_or_default();
    assert!(!line().contains("turret"), "one tool, no change: {}", line());
    run(&world, &mut history, "G2", "GT-0200", groove(67.0)).expect("grooves");
    run(&world, &mut history, "G3", "DR-0400", drill()).expect("drills");
    assert_eq!(line().matches("swing of the turret").count(), 1, "{}", line());
    assert!(line().contains("longest tool in the turret"), "{}", line());
}

#[test]
fn a_boring_bar_strikes_a_stop_with_its_head() {
    // The nose rides at radius 4.8 on +Y; the Ø10 head reaches to Y-5.2.
    let (world, mut history) = bore_world();
    pilot(&world, &mut history);
    steel(&world, &mut history, [-0.1, -4.0, 54.0], [0.1, -3.8, 55.0], true);
    create(&world, &mut history, "BR1", bore_params());
    let w = cache(&world, "BR1").expect("cached").warnings;
    assert!(w.iter().any(|w| matches!(w, Warning::FixtureHit { .. })), "the head through a stop went unnamed: {w:?}");
}

#[test]
fn a_clearance_at_the_entry_keeps_the_opening_rapid() {
    // The nose enters at 50 + 0.4 + 1: the clearance height is the same.
    let (world, mut history) = bore_world();
    pilot(&world, &mut history);
    let OpParams::BoringTurning { tolerance, top_z, bottom_z, feed, plunge_feed, picks, .. } = bore_params() else { unreachable!() };
    let params = OpParams::BoringTurning { tolerance, clearance_z: Height::fixed(51.4), top_z, bottom_z, feed, plunge_feed, picks };
    create(&world, &mut history, "BR1", params);
    let t = cache(&world, "BR1").expect("cached").path;
    assert_eq!(t.moves[0].kind, MoveKind::Rapid, "{:?}", &t.moves[..2]);
}

#[test]
fn the_front_of_a_long_bar_is_reached_from_each_kind_of_part() {
    // The default job again: nothing is added to a path that has both ends.
    let (world, mut history) = doc(step(), -2.0);
    history.execute(&world, AddTool::new(&world, "GT-0300", catalog_tool("GT-0300")).expect("a blade"));
    run(&world, &mut history, "F1", INSERT, finish()).expect("generates");
    in_front(&world, "F1", 0.8);
    let t = cache(&world, "F1").expect("cached").path;
    assert!(t.moves[0].from != t.moves[0].to, "no empty move where the path opens in front already");
}
