//! #6125 repro: M8 tapped holes modelled at the minor diameter, with a
//! 90/82-degree countersink or a counterbore step; a 6.8 mm tap drill
//! and a thread mill. Observational: prints each reading.
//!
//! Gate map: repro only (app::operation thread, drill verify).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod thread_support;

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use thread_support::{DRILL, DRILL_FLOOR, FLOOR, MULTI, R_M8, TOP, catalog_tool, drill, tap_drill, thread};

/// A Ø36 disc 0..20 with a revolved hole: `profile` runs from the top
/// edge of the hole down to the narrow wall's floor (r, z) pairs.
fn disc(profile: &[(f64, f64)]) -> Mesh {
    let n = 96;
    let at = |r: f64, k: usize, z: f64| {
        let a = std::f64::consts::TAU * (k % n) as f64 / n as f64;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let mut f = Vec::new();
    let quad = |a: Point3, b: Point3, c: Point3, d: Point3, f: &mut Vec<Triangle>| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    let (r_top, _) = profile[0];
    let (r_bot, z_bot) = profile[profile.len() - 1];
    for k in 0..n {
        quad(at(18.0, k, 0.0), at(18.0, k + 1, 0.0), at(18.0, k + 1, TOP), at(18.0, k, TOP), &mut f);
        quad(at(18.0, k, TOP), at(18.0, k + 1, TOP), at(r_top, k + 1, TOP), at(r_top, k, TOP), &mut f);
        for w in profile.windows(2) {
            let ((r0, z0), (r1, z1)) = (w[0], w[1]);
            quad(at(r1, k + 1, z1), at(r1, k, z1), at(r0, k, z0), at(r0, k + 1, z0), &mut f);
        }
        f.push(Triangle::new(Point3::new(0.0, 0.0, z_bot), at(r_bot, k, z_bot), at(r_bot, k + 1, z_bot)));
        f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), at(18.0, k + 1, 0.0), at(18.0, k, 0.0)));
    }
    Mesh::from_facets(f)
}

fn world(mesh: Mesh) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP }, Location::default());
    history.execute(&world, stock.expect("stock"));
    history.execute(&world, AddTool::new(&world, MULTI, catalog_tool(MULTI)).expect("tm"));
    history.execute(&world, AddTool::new(&world, DRILL, tap_drill(6.8)).expect("drill"));
    history.execute(&world, ImportModel::from_mesh("disc", mesh));
    (world, history)
}

fn warnings(world: &World, op: &str) -> Vec<String> {
    let e = model::find_by_name(world, op).expect("op");
    let cache = model::toolpath_of(world, &e).expect("cached path");
    cache.warnings.iter().filter(|w| w.blocks_post()).map(ToString::to_string).collect()
}

fn case(name: &str, profile: &[(f64, f64)]) {
    let mesh = disc(profile);
    let holes = camcraft_app::drilling::recognize(&mesh.facets);
    println!("== {name}: recognized {holes:?}");
    let (world, mut history) = world(mesh);
    // The 6.8 mm tap drill, through the recognised hole record.
    let mut dp = drill(3.4, DRILL_FLOOR);
    if let (OpParams::Drill { holes: hs, .. }, Some(h)) = (&mut dp, holes.first()) {
        hs[0] = camcraft_app::drilling::Hole { radius: 3.4, floor_z: DRILL_FLOOR, ..h.clone() };
    }
    let op = CreateOperation::new(&world, "Drill1", DRILL, SrcRef::Entity("disc".into()), dp).expect("create drill");
    history.execute(&world, op);
    match GenerateOperation::new(&world, "Drill1") {
        Ok(c) => {
            history.execute(&world, c);
            let w = warnings(&world, "Drill1");
            let g = w.iter().filter(|s| s.contains("finish surface") || s.to_lowercase().contains("gouge")).count();
            let r = w.iter().filter(|s| s.to_lowercase().contains("rapid")).count();
            println!("   drill 6.8: {} blocking ({g} gouge-like, {r} rapid-like): {w:?}", w.len());
        }
        Err(e) => println!("   drill 6.8 refused: {e}"),
    }
    let mut tp = thread(R_M8, Some(1.25), ThreadHand::Right, true);
    if let (OpParams::Thread { holes: hs, .. }, Some(h)) = (&mut tp, holes.first()) {
        hs[0] = camcraft_app::drilling::Hole { floor_z: FLOOR, ..h.clone() };
    }
    let op = CreateOperation::new(&world, "Thread1", MULTI, SrcRef::Entity("disc".into()), tp);
    match op {
        Err(e) => println!("   thread mill create refused: {e}"),
        Ok(c) => {
            history.execute(&world, c);
            match GenerateOperation::new(&world, "Thread1") {
                Ok(c) => {
                    history.execute(&world, c);
                    println!("   thread mill: blocking {:?}", warnings(&world, "Thread1"));
                }
                Err(e) => println!("   thread mill refused: {e}"),
            }
        }
    }
}

#[test]
fn repro_6125_readings() {
    let r = R_M8;
    case("plain M8 minor hole", &[(r, TOP), (r, DRILL_FLOOR)]);
    // 90-degree countersink to Ø10 (45 deg half angle).
    case("countersink 90", &[(5.0, TOP), (r, TOP - (5.0 - r)), (r, DRILL_FLOOR)]);
    // 82-degree countersink (41 deg half angle) to Ø10.
    let d82 = (5.0 - r) / 41f64.to_radians().tan();
    case("countersink 82", &[(5.0, TOP), (r, TOP - d82), (r, DRILL_FLOOR)]);
    // Counterbore Ø13, 5 deep.
    case("counterbore", &[(6.5, TOP), (6.5, 15.0), (r, 15.0), (r, DRILL_FLOOR)]);
}
