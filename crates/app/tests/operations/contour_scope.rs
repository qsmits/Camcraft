//! Scope of a whole-model Contour. Provenance: two concentric square walls with ruled faces.
use super::*;
use camcraft_app::geometry::Triangle;

fn plate_with_bore<const N: usize, const ROWS: usize>() -> Mesh {
    let mut facets = Vec::new();
    let mut quad = |a, b, c, d| {
        facets.push(Triangle::new(a, b, c));
        facets.push(Triangle::new(a, c, d));
    };
    let side = N / 4;
    let rim = |i: usize, r: f64, j: usize| {
        let v = r * (2.0 * (i % side) as f64 / side as f64 - 1.0);
        let (x, y) = match (i % N) / side {
            0 => (v, -r),
            1 => (r, v),
            2 => (-v, r),
            _ => (-r, -v),
        };
        Point3::new(x, y, 10.0 * j as f64 / ROWS as f64)
    };
    for i in 0..N {
        let k = i + 1;
        quad(rim(i, 20., 0), rim(k, 20., 0), rim(k, 20., ROWS), rim(i, 20., ROWS));
        quad(
            rim(i, 20., ROWS),
            rim(k, 20., ROWS),
            rim(k, 10., ROWS),
            rim(i, 10., ROWS),
        );
        quad(rim(i, 20., 0), rim(i, 10., 0), rim(k, 10., 0), rim(k, 20., 0));
        for j in 0..ROWS {
            quad(rim(i, 10., j), rim(i, 10., j + 1), rim(k, 10., j + 1), rim(k, 10., j));
        }
    }
    Mesh::from_facets(facets)
}

#[test]
fn existing_whole_model_never_trades_its_bore_for_the_outer_lap() {
    // The full scan estimate cannot afford the interior flank probes on this
    // 154k-facet plate. The true indexed sections remain cheap.
    let (world, mut h) = world_with(plate_with_bore::<96, 800>(), 60., 10., Point3::ZERO);
    let params = contour_params(10., 0., Side::Outside);
    let op = CreateOperation::new(&world, "All", TOOL, SrcRef::Entity("part".into()), params).expect("create");
    h.execute(&world, op);
    let e = model::find_by_name(&world, "All").expect("op");
    assert!(!model::operation_of(&world, &e).unwrap().area.outside_outline_only);
    let cmd = GenerateOperation::new(&world, "All").expect("indexed sections fit the budget");
    h.execute(&world, cmd);
    let path = &model::toolpath_of(&world, &e).expect("path").path;
    assert!(
        path.moves
            .iter()
            .any(|m| m.kind == MoveKind::Feed && m.to.z.abs() < 1e-6 && m.to.x.abs().max(m.to.y.abs()) < 10.),
        "lost the through bore: {:?}",
        path.notes
    );
    assert!(!path.notes.iter().any(|s| s.contains("outside outline only")));
}

#[test]
fn reloaded_all_rings_refuses_the_exhausted_budget_and_cannot_post() {
    // The reader visits the facets that reach a plane (#8524): here 4,000
    // full-height wall facets on each of 2,500 distinct tips. That must
    // exhaust the real 8M work allowance.
    let plate = plate_with_bore::<1000, 1>();
    assert_eq!(plate.facets.len(), 8000);
    let (world, mut h) = world_with(plate, 60., 10., Point3::ZERO);
    let mut params = contour_params(10., 0., Side::Outside);
    if let OpParams::Contour { stepdown, .. } = &mut params {
        *stepdown = 0.004;
    }
    let op = CreateOperation::new(&world, "All", TOOL, SrcRef::Entity("part".into()), params).expect("create");
    h.execute(&world, op);
    let file = camcraft_app::project::save_text(&world).expect("save");
    let loaded = new_world();
    camcraft_app::project::open(&loaded, &file).expect("reopen");
    let e = model::find_by_name(&loaded, "All").expect("op");
    assert!(!model::operation_of(&loaded, &e).unwrap().area.outside_outline_only);
    let err = GenerateOperation::new(&loaded, "All").err().expect("budget exhausted");
    assert!(err.to_string().contains("work budget"), "{err}");
    assert!(model::toolpath_of(&loaded, &e).is_none());
    posting::post_setup_unwritten(&loaded).expect_err("held until all outlines are generated");
}
