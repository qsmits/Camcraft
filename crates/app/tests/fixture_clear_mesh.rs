//! The view reads the steel as the post does: a fixture whose box the path stands in, and whose closed mesh leaves
//! the cutter room, is clear (the mesh acquits the box, as it does at the post); the same fixture imported
//! coarser than the importer promises is judged by its grown box alone, so the view keeps it solid.
//!
//! Gate map (M4.4): covers app::fixture_clear, app::fixture (meshes_for, for_each_workholding_box).

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock, TagFixture};
use camcraft_app::fixture_clear::clear_of;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn cube(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let c = |i: usize| p(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z });
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    quads.iter().flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))]).collect()
}

/// A face pass over a 60 x 60 x 20 stock, and the least X and Y and the greatest X of its path.
fn face_world() -> (World, History, (f64, f64, f64)) {
    let world = new_world();
    let mut history = History::default();
    let w = &world;
    history.execute(w, SetStock::new(w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    history.execute(w, AddTool::new(w, "EM-0400-2FL", tool).expect("tool"));
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    history.execute(w, CreateOperation::new(w, "Face1", "EM-0400-2FL", SrcRef::Stock, params).expect("op"));
    history.execute(w, GenerateOperation::new(w, "Face1").expect("generate"));
    let op = model::find_by_name(w, "Face1").expect("Face1");
    let path = model::toolpath_of(w, &op).expect("path").path;
    let at = path.moves.iter().flat_map(|m| [m.from, m.to]).fold((f64::MAX, f64::MAX, f64::MIN), |(a, b, c), q| (a.min(q.x), b.min(q.y), c.max(q.x)));
    (world, history, at)
}

/// What the gate says of the operation about a fixture.
fn gate_says(world: &World) -> Vec<String> {
    posting::verification_gate(world).into_iter().filter(|t| t.contains("Face1") && t.to_lowercase().contains("fixture")).collect()
}

/// Two jaws in one closed body, the cutter between them 3 mm from each: the box of the body holds the whole path.
fn vise(world: &World, history: &mut History, (x0, y0, x1): (f64, f64, f64)) {
    let mut tris = cube(p(x0 - 23.0, y0 - 10.0, -5.0), p(x0 - 3.0, y0 + 70.0, 21.0));
    tris.extend(cube(p(x1 + 3.0, y0 - 10.0, -5.0), p(x1 + 23.0, y0 + 70.0, 21.0)));
    history.execute(world, ImportModel::from_mesh("Vise", Mesh::from_facets(tris)));
    history.execute(world, TagFixture::new(world, "Vise", None).expect("mark"));
}

#[test]
fn a_mesh_that_leaves_the_cutter_room_acquits_the_box_and_a_coarse_import_does_not() {
    let (world, mut history, at) = face_world();
    vise(&world, &mut history, at);
    assert!(gate_says(&world).is_empty(), "the setup: the gate accepts, the mesh acquits the box: {:?}", gate_says(&world));
    assert_eq!(clear_of(&world, "Face1"), vec!["Vise".to_owned()], "the view lists it, as the gate accepts it");
    let e = model::find_by_name(&world, "Vise").expect("vise");
    camcraft_app::model_fidelity::set(&world, &e, Some(2.0));
    assert!(!gate_says(&world).is_empty(), "imported coarse: judged by the grown box, the gate names it");
    assert!(clear_of(&world, "Face1").is_empty(), "so the view keeps it solid");
}
