//! Provenance: a rectangular chamber vented through the right-hand wall.
use super::*;
use crate::common::solid_part::{plate_cell, walls};

#[test]
fn outside_only_skips_the_chamber_sealed_by_the_cutter() {
    check_neck(false);
    check_neck(true);
}

fn check_neck(pillar: bool) {
    let mut f = Vec::new();
    let rim = [
        (-20., -20.),
        (20., -20.),
        (20., -2.),
        (10., -2.),
        (10., -10.),
        (-10., -10.),
        (-10., 10.),
        (10., 10.),
        (10., 2.),
        (20., 2.),
        (20., 20.),
        (-20., 20.),
    ];
    walls(&rim, 0., 10., true, &mut f);
    for cell in [
        rect(-20., -20., 20., -10.),
        rect(-20., 10., 20., 20.),
        rect(-20., -10., -10., 10.),
        rect(10., -10., 20., -2.),
        rect(10., 2., 20., 10.),
    ] {
        plate_cell(&cell, None, 0., 10., &mut f);
    }
    if pillar {
        // The pillar's positive-winding offset is still inside the closed chamber.
        plate(&rect(-1., -1., 1., 1.), None, 0., 10., &mut f);
    }
    let (world, mut h) = world_with(Mesh::from_facets(f), 60., 10., Point3::ZERO);
    let op = CreateOperation::new(
        &world,
        "Outside",
        TOOL,
        SrcRef::Entity("part".into()),
        contour_params(10., 0., Side::Outside),
    )
    .expect("create")
    .with_proposed_source(&world);
    h.execute(&world, op);
    h.execute(&world, GenerateOperation::new(&world, "Outside").expect("generate"));
    let e = model::find_by_name(&world, "Outside").expect("op");
    let path = &model::toolpath_of(&world, &e).expect("path").path;
    assert!(
        path.moves
            .iter()
            .any(|m| m.kind == MoveKind::Feed && m.to.x < -22.9 && m.to.z.abs() < 1e-6)
    );
    assert!(
        path.moves
            .iter()
            .all(|m| m.to.z >= 10. || m.to.x.abs().max(m.to.y.abs()) > 10.),
        "a 6 mm tool cannot enter a 4 mm neck from the outside"
    );
    assert_eq!(
        path.notes.iter().filter(|s| s.contains("neck")).count(),
        1,
        "{:?}",
        path.notes
    );

    // A deliberate all-rings operation on the same part keeps the
    // accessible interior pass. Only the outside proposal suppresses it.
    let all = CreateOperation::new(
        &world,
        "All",
        TOOL,
        SrcRef::Entity("part".into()),
        contour_params(10., 0., Side::Outside),
    )
    .expect("explicit whole-model operation");
    h.execute(&world, all);
    h.execute(&world, GenerateOperation::new(&world, "All").expect("all outlines"));
    let e = model::find_by_name(&world, "All").expect("op");
    let path = &model::toolpath_of(&world, &e).expect("path").path;
    assert!(
        path.moves
            .iter()
            .any(|m| m.kind == MoveKind::Feed && m.to.z.abs() < 1e-6 && m.to.x.abs().max(m.to.y.abs()) < 10.),
        "all outlines lost the inside pass"
    );
}
