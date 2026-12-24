//! Contour setup clearance. Provenance: built-in vise dimensions and a rectangular clamp.
use super::*;
use camcraft_app::commands::{InsertVise, TagFixture, VisePlacement};
use camcraft_app::vise_jaws::contour_advice;

fn with_vise() -> (World, History) {
    let (world, mut h) = world_with(
        cube(Point3::new(-20., -20., 0.), Point3::new(20., 20., 15.)),
        50.,
        15.,
        Point3::ZERO,
    );
    let mut vise = camcraft_app::vise::size("5 in").expect("vise").half_open();
    vise.jaw_height = 4.;
    vise.housing_height = 12.;
    h.execute(
        &world,
        InsertVise::new(&world, &vise, None, VisePlacement::FitStock).expect("fit"),
    );
    (world, h)
}

#[test]
fn the_housing_stands_above_the_jaws() {
    let (world, _h) = with_vise();
    for z in [0., 8.] {
        let line = contour_advice(&world, None, &SrcRef::Entity("part".into()), Height::fixed(z)).expect("housing");
        assert!(
            line.contains("housing") && line.contains("12.500") && !line.contains("4.500"),
            "{line}"
        );
    }
}

#[test]
fn another_fixture_precludes_a_jaws_only_recommendation() {
    let (world, mut h) = with_vise();
    let clamp = cube(Point3::new(-25., -10., 0.), Point3::new(-21., 10., 14.));
    h.execute(&world, ImportModel::from_mesh("Stop", clamp));
    h.execute(&world, TagFixture::new(&world, "Stop", None).expect("clamp"));
    let line = contour_advice(&world, None, &SrcRef::Entity("part".into()), Height::fixed(0.)).expect("stop");
    assert!(
        line.contains("Stop") && !line.contains("4.500") && !line.contains("12.500"),
        "{line}"
    );
}

/// The owner's vise stands with parallels under the part: they cannot limit
/// a Bottom over the jaws, so the number stays.
#[test]
fn parallels_under_the_jaws_leave_the_number() {
    let (world, mut h) = with_vise();
    let bar = cube(Point3::new(-20., -18., -10.), Point3::new(20., -14., 0.));
    h.execute(&world, ImportModel::from_mesh("Parallels", bar));
    h.execute(&world, TagFixture::new(&world, "Parallels", None).expect("support"));
    let line = contour_advice(&world, None, &SrcRef::Entity("part".into()), Height::fixed(0.)).expect("housing");
    assert!(line.contains("12.500") && !line.contains("Parallels"), "{line}");
    assert_eq!(contour_advice(&world, None, &SrcRef::Entity("part".into()), Height::fixed(12.6)), None, "over all of them");
}

#[test]
fn tilted_vise_requires_a_clearance_check_instead_of_a_fixed_bottom() {
    use camcraft_app::commands::MoveFixture;
    use camcraft_app::geometry::quat_from_euler;
    let (world, mut h) = with_vise();
    let (name, _) = camcraft_app::fixture::tagged(&world, None).pop().expect("vise");
    let pose = Location {
        pos: Point3::ZERO,
        rot: quat_from_euler(0.1, 0., 0.),
    };
    h.execute(&world, MoveFixture::new(&world, &name, pose).expect("tilt"));
    let line = contour_advice(&world, None, &SrcRef::Entity("part".into()), Height::fixed(0.)).expect("vise");
    assert!(line.contains(&name) && !line.contains("Set Bottom"), "{line}");
}
