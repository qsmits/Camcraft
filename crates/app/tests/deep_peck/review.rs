//! #4095, review of #8022: a pre-positioning feed above the plunge feed is refused where the deepened
//! start has no pilot hole; the group is refused for radial holes and below the posted resolution;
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
fn the_group_is_refused_by_name_for_radial_holes_and_below_the_posted_resolution() {
    let (world, _h) = fresh();
    let mut p = drill(CycleChoice::Deep, 4.0, Some(group()));
    if let OpParams::Drill { cross, .. } = &mut p {
        cross.push(CrossHole { origin: Point3::new(20.0, 0.0, 5.0), dir: Point3::new(-1.0, 0.0, 0.0), radius: 3.0, entry_d: 0.0, floor_d: -6.0, through: false });
    }
    let why = refusal(&world, p);
    assert!(why.contains("deep-hole pecking is for the mill's Z holes, not for radial (cross) holes"), "{why}");
    let why = refusal(&world, drill(CycleChoice::Deep, 4.0, Some(DeepPeck { advance_stop: 0.0005, ..group() })));
    assert!(why.contains("the advance stop 0.000500 mm is under the posted resolution 0.001 mm"), "{why}");
}

/// Review of #8022: v105 is #7907's, v106 is #8037's and v107 is the UI branch's of this issue. The
/// number of this step is 108; whoever merges later renumbers.
#[test]
fn the_project_step_takes_the_number_108() {
    assert_eq!(project::DEEP_PECK_PROJECT_VERSION, 108);
}
