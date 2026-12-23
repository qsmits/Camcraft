//! #4095, review of #8022: a pre-positioning feed above the plunge feed is refused where the deepened
//! start has no pilot hole; the group is refused for radial holes and below its smallest length;
//! the project step takes the number 108.
//!
//! Provenance: our own tests of the deep-hole pecking group (see the parent module).

use super::*;
use camcraft_app::drilling::CrossHole;
use camcraft_app::geometry::Point3;

/// Review of #8022: the deepened start is a feed at the pre-positioning feed. Where the stock ahead
/// is not open to the start, a feed above the plunge feed would cut solid stock at a free feed: refused
/// by name. A feed at the plunge feed or less stays a note; a pilot hole ahead keeps the free feed.
#[test]
fn a_pre_positioning_feed_above_the_plunge_feed_is_refused_where_the_start_has_no_pilot_hole() {
    let fast = DeepPeck { start_depth: 3.0, preposition_feed: Some(500.0), ..group() };
    let (world, mut h) = fresh();
    h.execute(&world, create(&world, "D1", drill(CycleChoice::Deep, 4.0, Some(fast))).expect("the door passes it"));
    let why = generate_refusal(&world, "D1");
    assert!(why.contains("pre-positioning feed") && why.contains("solid stock") && why.contains("hole 1"), "{why}");
    assert!(why.contains("drill a pilot first") && why.contains("plunge feed"), "the fix is named: {why}");
    // At the plunge feed (100) or less the start only notes the missing pilot.
    for f in [Some(100.0), Some(40.0), None] {
        let (world, mut h) = fresh();
        let t = made(&world, &mut h, "D1", drill(CycleChoice::Deep, 4.0, Some(DeepPeck { preposition_feed: f, ..fast })));
        assert!(said(&t, "no pilot hole"), "{f:?}: {:?}", t.notes);
    }
    // A start in the air above the stock needs no pilot: the free feed stays.
    let (world, mut h) = fresh();
    made(&world, &mut h, "D1", drill(CycleChoice::Deep, 4.0, Some(DeepPeck { start_depth: 1.0, ..fast })));
    // A drill of the same size ahead is the pilot: the free feed stays.
    let (world, mut h) = fresh();
    made(&world, &mut h, "Pilot", drill(CycleChoice::Drill, 0.0, None));
    let t = made(&world, &mut h, "D1", drill(CycleChoice::Deep, 4.0, Some(fast)));
    assert!(!said(&t, "no pilot hole"), "{:?}", t.notes);
}

#[test]
fn the_group_is_refused_by_name_for_radial_holes_and_below_its_smallest_length() {
    let (world, _h) = fresh();
    let mut p = drill(CycleChoice::Deep, 4.0, Some(group()));
    if let OpParams::Drill { cross, .. } = &mut p {
        cross.push(CrossHole { origin: Point3::new(20.0, 0.0, 5.0), dir: Point3::new(-1.0, 0.0, 0.0), radius: 3.0, entry_d: 0.0, floor_d: -6.0, through: false });
    }
    let why = refusal(&world, p);
    assert!(why.contains("deep-hole pecking is for the mill's Z holes, not for radial (cross) holes"), "{why}");
    let why = refusal(&world, drill(CycleChoice::Deep, 4.0, Some(DeepPeck { advance_stop: 0.0005, ..group() })));
    assert!(why.contains("the advance stop 0.000500 mm is under 0.005 mm"), "{why}");
}

/// Review of #8022: one step of an inch program (0.0001 in) can write the advance stop and the cut depth
/// as the same Z. It is refused in both units, because the unit can change after the path is made; two
/// steps (0.0002 in) make a chain.
#[test]
fn an_advance_stop_of_one_inch_step_is_refused_in_each_unit() {
    let stop = |inches: f64| drill(CycleChoice::Deep, 4.0, Some(DeepPeck { advance_stop: inches * 25.4, ..group() }));
    let (world, mut h) = fresh();
    let why = refusal(&world, stop(0.0001));
    assert!(why.contains("the advance stop 0.002540 mm is under 0.005 mm"), "{why}");
    units::set(&world, Unit::Inches);
    let why = refusal(&world, stop(0.0001));
    assert!(why.contains("the advance stop 0.00010000 in is under 0.00020 in"), "{why}");
    made(&world, &mut h, "D1", stop(0.0002));
}

/// Review of #8022: v105 is #7907's, v106 is #8037's and v107 is the UI branch's of this issue. The
/// number of this step is 108; whoever merges later renumbers.
#[test]
fn the_project_step_takes_the_number_108() {
    assert_eq!(project::DEEP_PECK_PROJECT_VERSION, 108);
}

/// The read-back holds each move of a deep-hole pecking hole to the plan, not only its bottom: a feed into solid
/// stock at five times the plunge feed, and a hole with no pecks, both reach the planned depth.
#[test]
fn the_read_back_finds_a_changed_feed_or_peck_in_the_posted_cycle() {
    let start = DeepPeck { start_depth: 3.0, preposition_feed: Some(40.0), ..group() };
    let cases = [(start, "Q253=+40", "Q253=+500"), (group(), "Q202=+3", "Q202=+12"), (group(), "Q258=+1 ~\n  Q259=+1", "Q258=+0.5 ~\n  Q259=+0.5")];
    for (deep, find, with) in cases {
        let (world, mut h) = picomax(&[0.0]);
        let mut p = drill(CycleChoice::Deep, 3.0, Some(deep));
        if let OpParams::Drill { holes, .. } = &mut p {
            *holes = vec![Hole { xy: Point2::new(0.0, 0.0), radius: 4.0, entry_z: 10.0, floor_z: 2.0, through: false, stepped: false }];
        }
        made(&world, &mut h, "D", p);
        let posted = camcraft_app::posting::post_setup_unwritten(&world).expect("posts");
        let good = readback::readback(&world, &posted.program).expect("reads");
        assert!(readback::problems(&good).is_empty(), "{:#?}", readback::problems(&good));
        let wrong = posted.program.replacen(find, with, 1);
        assert_ne!(wrong, posted.program, "{find}:\n{}", posted.program);
        let problems = readback::problems(&readback::readback(&world, &wrong).expect("reads"));
        assert!(problems.iter().any(|p| p.contains("plan-match")), "{find} -> {with}: {problems:#?}");
    }
}
