//! A new 2D Contour cuts the outside outline of the one part (#6099): the
//! MCP `add_operation` door with no source, the same seed as the window's.
//!
//! Gate map (M4.4): covers app::operation::seed (seed_source),
//! app::pick::outline, app::pick::outline_input, app::mcp::edit.
//! Lane shape (M4.4): all tests here run in seconds.
//! Provenance: our own blocks; no vendor material.

use camcraft_app::commands::{AddTool, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::mcp::{LiveGate, LiveOptions, answer_live_with};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, OpParams, SrcRef, contour_auto_side, resolve_height};
use camcraft_app::project;
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

const MILL: &str = "EM-1000-4FL";

/// A square frustum of four walls between two levels, and its two lids.
fn prism(tris: &mut Vec<Triangle>, (r0, z0): (f64, f64), (r1, z1): (f64, f64), inward: bool) {
    let c = |r: f64, i: usize, z: f64| {
        let [x, y] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]][i % 4];
        Point3::new(x * r, y * r, z)
    };
    for i in 0..4 {
        let quad = [c(r0, i, z0), c(r0, i + 1, z0), c(r1, i + 1, z1), c(r1, i, z1)];
        for [a, b, d] in [[0, 1, 2], [0, 2, 3]] {
            let t = if inward { Triangle::new(quad[a], quad[d], quad[b]) } else { Triangle::new(quad[a], quad[b], quad[d]) };
            tris.push(t);
        }
    }
}

/// A 50 x 50 x 20 plate with a 20 x 20 opening through it.
fn plate_with_opening() -> Mesh {
    let mut t = Vec::new();
    prism(&mut t, (25.0, 0.0), (25.0, 20.0), false);
    prism(&mut t, (10.0, 0.0), (10.0, 20.0), true);
    prism(&mut t, (25.0, 20.0), (10.0, 20.0), false);
    prism(&mut t, (25.0, 0.0), (10.0, 0.0), true);
    Mesh::from_facets(t)
}

/// A pyramid stump that is wide at `z` 10 and narrow at both ends: no rim at
/// its bottom or its top is the outside of the part.
fn waisted() -> Mesh {
    let mut t = Vec::new();
    prism(&mut t, (15.0, 0.0), (25.0, 10.0), false);
    prism(&mut t, (25.0, 10.0), (15.0, 20.0), false);
    prism(&mut t, (15.0, 20.0), (1e-3, 20.0), false);
    prism(&mut t, (15.0, 0.0), (1e-3, 0.0), true);
    Mesh::from_facets(t)
}

fn job(parts: Vec<(&str, Mesh)>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    for (name, mesh) in parts {
        h.execute(&world, ImportModel::from_mesh(name, mesh));
    }
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 22.0 }, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, MILL, tool).expect("tool"));
    (world, h)
}

fn add(world: &World, h: &mut History, args: Value) -> Operation {
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "add_operation", "arguments": args.clone() } });
    let options = LiveOptions { gate: LiveGate::allow_once("add_operation", args), ..LiveOptions::default() };
    let reply = answer_live_with(world, h, None, &line.to_string(), &options).reply.expect("reply");
    let reply: Value = serde_json::from_str(&reply).expect("JSON");
    let name = reply["result"]["structuredContent"]["operation"].as_str().unwrap_or_else(|| panic!("{reply}")).to_owned();
    stored(world, &name)
}

fn stored(world: &World, name: &str) -> Operation {
    model::operation_of(world, &model::find_by_name(world, name).expect("name")).expect("operation")
}

fn contour(name: &str) -> Value {
    json!({ "kind": "2D Contour", "tool": MILL, "name": name })
}

#[test]
fn a_new_contour_cuts_round_the_part_and_not_its_opening() {
    let (world, mut h) = job(vec![("plate", plate_with_opening())]);
    let op = add(&world, &mut h, contour("C"));
    let SrcRef::Selection(items) = &op.src else { panic!("edge picks: {:?}", op.src) };
    assert!(!items.is_empty() && items.iter().all(|g| g.entity == "plate" && matches!(g.feature, FeatureSel::Chain(_))), "{items:?}");
    assert_eq!(contour_auto_side(&world, None, &op.src, &op.params), Some(false), "outside");
    h.execute(&world, GenerateOperation::new(&world, "C").expect("generate"));
    let path = model::toolpath_of(&world, &model::find_by_name(&world, "C").expect("C")).expect("a path");
    assert!(!path.warnings.iter().any(|w| w.blocks_post()), "{:?}", path.warnings);
    let feeds: Vec<_> = path.path.moves.iter().filter(|m| m.kind != camcraft_app::cl::MoveKind::Rapid).collect();
    assert!(feeds.iter().any(|m| m.to.z.abs() < 1e-6), "down to the bottom of the part");
    for m in feeds {
        assert!(m.to.x.abs().max(m.to.y.abs()) >= 25.0 - 1e-6, "in the opening: {:?}", m.to);
    }
    // A cut starts at the stock, 2 over the part.
    let OpParams::Contour { top_z, .. } = op.params else { panic!("contour") };
    assert_eq!(resolve_height(&world, None, Some(&op.src), top_z), Some(22.0));
}

#[test]
fn the_outline_comes_back_from_a_file_without_a_word_of_its_own() {
    let (world, mut h) = job(vec![("plate", plate_with_opening())]);
    let op = add(&world, &mut h, contour("C"));
    let text = project::save_text(&world).expect("save");
    assert!(!text.contains("outside_outline"));
    assert!(h.undo(&world));
    assert!(model::find_by_name(&world, "C").is_none());
    assert!(h.redo(&world));
    assert_eq!(stored(&world, "C").src, op.src);
}

#[test]
fn without_one_sure_outline_the_stock_stays_the_source() {
    let block = |x: f64| cube(Point3::new(x, 0.0, 0.0), Point3::new(x + 10.0, 10.0, 10.0));
    for (why, parts) in [
        ("no part", vec![]),
        ("two parts", vec![("a", block(0.0)), ("b", block(20.0))]),
        ("no rim is the outside", vec![("waisted", waisted())]),
    ] {
        let (world, mut h) = job(parts);
        assert_eq!(add(&world, &mut h, contour("C")).src, SrcRef::Stock, "{why}");
    }
}

#[test]
fn a_source_that_is_named_and_another_kind_stay_as_they_were() {
    let (world, mut h) = job(vec![("plate", plate_with_opening())]);
    let mut named = contour("Named");
    named["source"] = json!("stock");
    assert_eq!(add(&world, &mut h, named).src, SrcRef::Stock);
    let pocket = json!({ "kind": "2D Pocket", "tool": MILL, "name": "P" });
    assert_eq!(add(&world, &mut h, pocket).src, SrcRef::Stock);
}
