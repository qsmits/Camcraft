//! #8351: a turning pass that cuts much deeper than it is made for is named
//! with its depth. A finish put before its rough takes the whole bar in one
//! pass: every move is a clean feed, and only the depth says that it is
//! wrong. Deeper than the insert's cutting length, it holds the post.
//!
//! Gate map (M4.4): covers camcraft_app::operation (turning_depth),
//! camcraft_app::verify (HeavyCut), camcraft_app::posting.
//! Lane shape (M4.4): all tests here run in seconds.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{ChangeTool, ImportModel};
use camcraft_app::operation::{Height, OpParams};
use camcraft_app::verify::{HeavyPass, Warning};

use super::common::bore::*;
use super::turning_cut_way::{doc, finish, multi, post, rough, run, step, INSERT};

/// (depth, limit, pass, held) of the one heavy cut that `op` names.
fn heavy(world: &World, op: &str) -> Option<(f64, f64, HeavyPass, bool)> {
    let w = cache(world, op).expect("cached").warnings;
    let mut found = w.iter().filter_map(|w| match *w {
        Warning::HeavyCut { depth_mm, limit_mm, by, held, .. } => Some((depth_mm, limit_mm, by, held)),
        _ => None,
    });
    let first = found.next();
    assert!(found.next().is_none(), "one finding for each operation: {w:?}");
    first
}

#[test]
fn a_finish_with_no_rough_before_it_says_how_deep_it_cuts() {
    // A 44 mm bar to a 30 mm neck: 7 mm on radius.
    let (world, mut history) = doc(step(), -2.0);
    run(&world, &mut history, "F1", INSERT, finish()).expect("generates");
    let (depth, limit, by, held) = heavy(&world, "F1").expect("the whole bar in one pass went unnamed");
    assert!((depth - 7.0).abs() < 0.05, "{depth}");
    assert_eq!((limit, by, held), (1.5, HeavyPass::Finish, false));
    let words = cache(&world, "F1").expect("cached").warnings[0].to_string();
    assert!(words.contains("mm deep on radius") && words.contains("put Profile Rough before it"), "{words}");
    post(&world, "deep").expect("the insert's edge covers it: to look at, not held");
}

#[test]
fn a_rough_before_the_finish_leaves_nothing_to_say() {
    for (name, first) in [("rough", rough()), ("multi", multi())] {
        let (world, mut history) = doc(step(), -2.0);
        run(&world, &mut history, "A1", INSERT, first).expect("generates");
        run(&world, &mut history, "F1", INSERT, finish()).expect("generates");
        assert_eq!(heavy(&world, "A1"), None, "{name}: a ladder's own rungs");
        assert_eq!(heavy(&world, "F1"), None, "{name}: the leave");
    }
}

#[test]
fn a_ladder_with_steps_wider_than_the_nose_is_not_too_deep_at_a_shoulder() {
    // Steps of 1.2 with a nose of 0.8: the rung before never reaches the last
    // 0.4 mm in front of the shoulder, and 7 mm of bar stands over it there.
    let (world, mut history) = doc(step(), -2.0);
    let mut params = rough();
    let OpParams::ProfileRough { stepdown, .. } = &mut params else { unreachable!() };
    *stepdown = 1.2;
    run(&world, &mut history, "R1", INSERT, params).expect("generates");
    assert_eq!(heavy(&world, "R1"), None);
}

#[test]
fn a_cut_deeper_than_the_edge_holds_the_post() {
    let (world, mut history) = doc(step(), -2.0);
    let mut small = catalog_tool(INSERT);
    small.flute_len = 5.0;
    history.execute(&world, ChangeTool::new(&world, INSERT, small).expect("a small insert"));
    run(&world, &mut history, "F1", INSERT, finish()).expect("generates");
    let (depth, limit, _, held) = heavy(&world, "F1").expect("named");
    assert!((depth - 7.0).abs() < 0.05 && limit == 5.0 && held, "{depth} {limit} {held}");
    let e = post(&world, "edge").expect_err("7 mm on a 5 mm edge posted");
    assert!(e.contains("post blocked") && e.contains("cutting length of its insert"), "{e}");
}

#[test]
fn a_finish_that_enters_through_uncut_bar_in_front_of_it_is_named() {
    // Only the big end: the pass comes in along the bar at radius 20, 2 mm
    // under the skin, through all the stock in front of it.
    let (world, mut history) = doc(step(), -2.0);
    let OpParams::ProfileFinish { tolerance, clearance_z, bottom_z, feed, plunge_feed, picks, .. } = finish() else { unreachable!() };
    let big = OpParams::ProfileFinish { tolerance, clearance_z, top_z: Height::fixed(15.0), bottom_z, feed, plunge_feed, picks };
    run(&world, &mut history, "F1", INSERT, big).expect("generates");
    let (depth, ..) = heavy(&world, "F1").expect("named");
    assert!((depth - 2.0).abs() < 0.05, "{depth}");
}

#[test]
fn a_bore_much_wider_than_its_pilot_is_named() {
    // A pilot of 11.2 mm in a 17 mm bore: 2.9 mm on radius.
    let (world, mut history) = bore_world();
    let wide = revolve(&[(0.0, -50.0), (BLANK, -50.0), (BLANK, 50.0), (8.5, 50.0), (8.5, FLOOR), (0.0, FLOOR)]);
    history.execute(&world, ImportModel::from_mesh("wide", wide));
    pilot(&world, &mut history);
    create_on(&world, &mut history, "BR1", "BR-1000", "wide", bore_params());
    let (depth, _, by, held) = heavy(&world, "BR1").expect("named");
    assert!(by == HeavyPass::Bore && !held && (2.0..3.1).contains(&depth), "{depth}");
    // A bore that the pilot nearly fills says nothing.
    let (world, mut history) = bore_world();
    pilot(&world, &mut history);
    create(&world, &mut history, "BR1", bore_params());
    assert_eq!(heavy(&world, "BR1"), None);
}
