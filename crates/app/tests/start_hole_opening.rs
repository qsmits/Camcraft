//! Flow slice 52h: a start hole in a modeled opening of any shape. The place
//! that the pick gives stands inside the opening, clear of each wall by an
//! independent distance calculation; an opening without room is refused with
//! both diameters; the command holds the page and MCP to one law; a Wire
//! Contour (die) takes the hole and generates.
//! Provenance: our own fixtures; the wire condition is synthetic, from no
//! machine's manual. No vendor material.
//!
//! Gate map: covers app::start_hole_room, app::commands (SetStartHoles),
//! app::mcp::start_holes_tools, geometry::geo2d (most_room).

use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use camcraft_app::commands::setup_start_holes::SetStartHoles;
use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SetSetupMachine, SetStock};
use camcraft_app::geo2d::{Loop, Point2, Region};
use camcraft_app::geometry::{Mesh, Point3, Triangle, feature};
use camcraft_app::mcp::Server;
use camcraft_app::operation::{self, FeatureSel, GeoSel, OpParams, SrcRef, WireSide, wire_defaults};
use camcraft_app::schema::Location;
use camcraft_app::setup_start_holes::{self as store, StartHole};
use camcraft_app::start_hole_room::{self as room, Place};
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use camcraft_app::{machine, model};

const WIRE: &str = include_str!("edm/wire-edm.mch");
/// Synthetic: wire 0.25, gap 0.04, so the kerf is 0.33 wide.
const TABLE: &str = r#"[{ "id": "C110", "name": "rough", "gap": 0.04, "wire_diameter": 0.25, "role": "rough" }]"#;
const KERF: f64 = 0.33;
/// The plate's thickness.
const TOP: f64 = 12.0;

type Ring = Vec<(f64, f64)>;

fn circle(c: (f64, f64), r: f64, n: u32) -> Ring {
    (0..n).map(|i| std::f64::consts::TAU * f64::from(i) / f64::from(n)).map(|a| (c.0 + r * a.cos(), c.1 + r * a.sin())).collect()
}

fn rectangle() -> Ring {
    vec![(-15.0, -5.0), (15.0, -5.0), (15.0, 5.0), (-15.0, 5.0)]
}

/// Two arms 10 wide and 30 long; its middle (11, 11) is in the material.
fn ell() -> Ring {
    vec![(0.0, 0.0), (30.0, 0.0), (30.0, 10.0), (10.0, 10.0), (10.0, 30.0), (0.0, 30.0)]
}

/// A disc of radius 20 without a disc of radius 18 that stands 5 to +X: 7
/// wide at its widest, and its middle is in the material.
fn crescent() -> Ring {
    let disc = |c, r| Region::new(vec![ring(&circle(c, r, 360))]).expect("disc");
    let moon = disc((0.0, 0.0), 20.0).difference(&disc((5.0, 0.0), 18.0)).expect("crescent");
    let [one] = moon.loops() else { panic!("one crescent: {}", moon.loops().len()) };
    one.points().iter().map(|p| (p.x, p.y)).collect()
}

fn ring(pts: &[(f64, f64)]) -> Loop {
    Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop")
}

/// A plate of 100 x 100 x 12 about X0 Y0 with `openings` through it.
fn plate(openings: &[Ring]) -> Mesh {
    let mut loops = vec![ring(&[(-50.0, -50.0), (50.0, -50.0), (50.0, 50.0), (-50.0, 50.0)])];
    loops.extend(openings.iter().map(|o| ring(o)));
    let area = Region::new(loops).expect("plate");
    let at = |p: Point2, z: f64| Point3::new(p.x, p.y, z);
    let mut f = Vec::new();
    for [a, b, c] in area.triangles().expect("faces") {
        f.push(Triangle::new(at(a, TOP), at(b, TOP), at(c, TOP)));
        f.push(Triangle::new(at(a, 0.0), at(c, 0.0), at(b, 0.0)));
    }
    for l in area.loops() {
        let p = l.points();
        for (i, a) in p.iter().enumerate() {
            let b = p[(i + 1) % p.len()];
            f.push(Triangle::new(at(*a, 0.0), at(b, 0.0), at(b, TOP)));
            f.push(Triangle::new(at(*a, 0.0), at(b, TOP), at(*a, TOP)));
        }
    }
    Mesh::from_facets(f)
}

/// Setup1 on a wire EDM machine, with the plate and its stock.
fn job(openings: &[Ring]) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let mut v: Value = serde_json::from_str(WIRE).expect("template");
    v["edm"]["conditions"] = serde_json::from_str(TABLE).expect("conditions");
    let m = machine::parse_mch(&v.to_string()).expect("machine");
    h.execute(&world, LoadMachine::new(&world, "wire.mch".into(), Some(m)).expect("mount"));
    let mounted = machine::of(&world);
    h.execute(&world, AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    h.execute(&world, ImportModel::from_mesh("plate", plate(openings)));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: TOP }, Location::default()).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetSetupMachine::new(&world, "Setup1", Some(mounted)).expect("the wire machine"));
    (world, h)
}

/// The place in the opening under `click`.
fn placed(world: &World, click: [f64; 2], diameter: f64) -> Result<Place, String> {
    let part = room::shape(world, Some("Setup1"), "plate").expect("the plate reads");
    let opening = part.under(click).expect("an opening under the click");
    room::place(world, Some("Setup1"), &part, opening, diameter)
}

/// The distance from `at` to `wall`, by samples each 0.01 mm: nothing of the
/// code under test.
fn sampled(wall: &[(f64, f64)], at: [f64; 2]) -> f64 {
    let mut best = f64::INFINITY;
    for (i, a) in wall.iter().enumerate() {
        let b = wall[(i + 1) % wall.len()];
        let n = ((b.0 - a.0).hypot(b.1 - a.1) / 0.01).ceil().max(1.0) as u32;
        for k in 0..=n {
            let t = f64::from(k) / f64::from(n);
            best = best.min((a.0 + t * (b.0 - a.0) - at[0]).hypot(a.1 + t * (b.1 - a.1) - at[1]));
        }
    }
    best
}

/// The winding of `wall` round `at`: 1 turn for a point inside.
fn turns(wall: &[(f64, f64)], at: [f64; 2]) -> i32 {
    let angle = |p: &(f64, f64)| (p.1 - at[1]).atan2(p.0 - at[0]);
    let mut sum = 0.0;
    for (i, a) in wall.iter().enumerate() {
        let d = angle(&wall[(i + 1) % wall.len()]) - angle(a);
        sum += (d + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    }
    (sum / std::f64::consts::TAU).round() as i32
}

/// The place stands in `wall`, and a hole of 1 mm with the kerf is clear.
fn clear(wall: &[(f64, f64)], p: Place) -> f64 {
    assert_eq!(turns(wall, p.at).abs(), 1, "inside the opening: {p:?}");
    let d = sampled(wall, p.at);
    assert!(d >= 0.5 + KERF - 1e-4, "the hole and the kerf are clear of the wall: {d} at {p:?}");
    assert!((d - p.room).abs() < 0.01, "the room it says is the room there: {d} against {p:?}");
    d
}

fn hole(at: [f64; 2]) -> StartHole {
    StartHole { at, made_by: None }
}

#[test]
fn a_rectangle_gives_its_middle_and_a_circle_its_centre() {
    let round = circle((30.0, 30.0), 6.0, 96);
    let (world, _h) = job(&[rectangle(), round]);
    assert!((room::kerf_width(&world, Some("Setup1")) - KERF).abs() < 1e-12, "the wire and a gap on each side");
    let p = placed(&world, [12.0, 3.0], 1.0).expect("room");
    assert!(p.at[0].abs() < 1e-6 && p.at[1].abs() < 1e-6 && p.round.is_none(), "the middle: {p:?}");
    assert!((clear(&rectangle(), p) - 5.0).abs() < 1e-3);
    let p = placed(&world, [33.0, 28.0], 1.0).expect("room");
    assert!((p.at[0] - 30.0).abs() < 1e-3 && (p.at[1] - 30.0).abs() < 1e-3, "the centre: {p:?}");
    assert!((p.round.expect("a round hole") - 12.0).abs() < 0.01, "{p:?}");
}

/// The circle in the corner of the L touches both outer walls and the inner
/// corner: r = 10 * sqrt(2) / (1 + sqrt(2)).
#[test]
fn an_l_gives_the_point_with_the_most_room_not_its_middle() {
    let (world, _h) = job(&[ell()]);
    let p = placed(&world, [25.0, 5.0], 1.0).expect("room");
    let most = 10.0 * 2f64.sqrt() / (1.0 + 2f64.sqrt());
    assert!((clear(&ell(), p) - most).abs() < 0.02, "the most room {most}: {p:?}");
}

#[test]
fn a_crescent_gives_a_point_in_its_thick_part() {
    let (world, _h) = job(&[crescent()]);
    let p = placed(&world, [-16.0, 2.0], 1.0).expect("room");
    let d = clear(&crescent(), p);
    assert!((d - 3.5).abs() < 0.02 && (p.at[0] + 16.5).abs() < 0.3, "half of its 7 mm: {d} at {p:?}");
}

#[test]
fn an_opening_without_room_is_refused_with_both_diameters() {
    let (world, _h) = job(&[ell(), circle((-30.0, -30.0), 1.0, 48)]);
    let why = placed(&world, [25.0, 5.0], 12.0).expect_err("too large");
    assert!(why.contains("\u{d8} 12.000 mm does not fit") && why.contains("\u{d8} 11.0"), "{why}");
    // A small round hole is the start hole itself; a larger one cuts it.
    assert!(placed(&world, [-30.0, -30.0], 1.0).is_ok());
    let why = placed(&world, [-30.0, -30.0], 3.0).expect_err("larger than the modeled hole");
    assert!(why.contains("\u{d8} 3.000 mm") && why.contains("\u{d8} 2.0"), "{why}");
    for bad in [0.0, -1.0, f64::NAN, 1e6] {
        assert!(placed(&world, [25.0, 5.0], bad).expect_err("no hole").contains("no hole for a wire"));
    }
}

/// One law at the command, thus for the page and MCP: a typed place that
/// cuts a finished wall, or the kerf along it, is refused; one undo step.
#[test]
fn the_command_refuses_a_hole_that_cuts_a_finished_wall() {
    let (world, mut h) = job(&[ell()]);
    let set = |at, d| SetStartHoles::sized(&world, "Setup1", vec![hole(at)], d);
    // 0.5 + 0.33 = 0.83 to the wall at X0.
    let why = set([0.80, 15.0], 1.0).expect_err("0.8 is too near").to_string();
    assert!(why.contains("start hole 1") && why.contains("needs 0.830 mm") && why.contains("there is 0.800 mm"), "{why}");
    assert!(set([0.84, 15.0], 1.0).is_ok());
    assert!(set([-0.5, 15.0], 1.0).is_err(), "from the side of the material the hole cuts the wall too");
    assert!(set([5.0, 20.0], 10.0).is_err(), "a hole as wide as the arm");
    assert!(set([-30.0, -30.0], 1.0).is_ok(), "in the plate, far from each wall, as before");
    // A hole that stands already is not judged again.
    let entity = model::find_by_name(&world, "Setup1").expect("setup");
    store::set(&world, &entity, vec![hole([0.1, 15.0])]);
    let steps = h.done_len();
    h.execute(&world, SetStartHoles::new(&world, "Setup1", vec![hole([0.1, 15.0]), hole([5.0, 5.0])]).expect("the new hole has room"));
    assert_eq!(h.done_len(), steps + 1, "one step");
    assert!(h.undo(&world));
    assert_eq!(store::of(&world, "Setup1"), vec![hole([0.1, 15.0])]);
}

#[test]
fn mcp_follows_the_law_of_the_page() {
    let path = std::env::temp_dir().join(format!("camcraft-start-hole-{}.stl", std::process::id()));
    let mut text = String::from("solid plate\n");
    for t in plate(&[ell()]).facets.iter() {
        text += "facet normal 0 0 0\nouter loop\n";
        for p in [t.a, t.b, t.c] {
            text += &format!("vertex {} {} {}\n", p.x, p.y, p.z);
        }
        text += "endloop\nendfacet\n";
    }
    std::fs::write(&path, text + "endsolid plate\n").expect("the part file");
    let mut server = Server::new();
    server.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } })).expect("initialize");
    let mut call = |name: &str, args: Value| {
        let reply = server.handle(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": name, "arguments": args } })).expect("a reply");
        (reply["result"]["isError"] == json!(true), reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned())
    };
    let imported = call("import_model", json!({ "path": path.display().to_string() }));
    assert!(std::fs::remove_file(&path).is_ok());
    assert!(!imported.0, "{}", imported.1);
    assert!(!call("set_stock", json!({ "box": { "dx": 100.0, "dy": 100.0, "dz": 12.0 } })).0);
    assert!(!call("add_setup", json!({})).0);
    let (refused, why) = call("set_start_holes", json!({ "holes": [{ "at": [0.6, 15.0] }] }));
    assert!(refused && why.contains("too near the finished wall"), "{why}");
    let (refused, why) = call("set_start_holes", json!({ "holes": [{ "at": [5.0, 20.0] }], "diameter": 10.0 }));
    assert!(refused && why.contains("\u{d8} 10.000 mm"), "{why}");
    let (refused, why) = call("set_start_holes", json!({ "holes": [{ "at": [5.0, 20.0] }], "diameter": "wide" }));
    assert!(refused && why.contains("must be a number"), "{why}");
    let (refused, why) = call("set_start_holes", json!({ "holes": [{ "at": [5.0, 20.0] }], "diameter": 3.0 }));
    assert!(!refused, "{why}");
}

/// The die round the L takes the picked hole as its start and generates.
#[test]
fn a_die_takes_the_hole_in_the_l_and_generates() {
    let (world, mut h) = job(&[ell()]);
    let at = placed(&world, [5.0, 25.0], 1.0).expect("room").at;
    h.execute(&world, SetStartHoles::new(&world, "Setup1", vec![hole(at)]).expect("the hole"));
    let part = model::find_by_name(&world, "plate").expect("plate");
    let f = model::features_of(&world, &part).expect("features");
    let on_mouth = |c: &feature::Chain| {
        let p = feature::chain_points(&f, c);
        !p.is_empty() && p.iter().all(|q| (q[2] - TOP).abs() < 1e-9 && q[0].abs() < 40.0 && q[1].abs() < 40.0)
    };
    let picks: Vec<GeoSel> =
        feature::chains(&f).into_iter().filter(on_mouth).map(|c| GeoSel { entity: "plate".into(), feature: FeatureSel::Chain(c.id) }).collect();
    assert_eq!(picks.len(), 6, "the six edges of the L");
    let src = SrcRef::Selection(picks);
    let mut params = operation::seed_params(operation::OpType::WireContour.ordinal());
    let OpParams::WireContour(w) = &mut params else { panic!("a Wire Contour") };
    (w.side, w.condition) = (WireSide::Die, "C110".into());
    (w.top_z, w.bottom_z) = (operation::Height::fixed(TOP), operation::Height::fixed(0.0));
    w.picks.start.clear();
    // The L has sharp inside corners; the wire may leave its radius there.
    w.sharp_corners = true;
    assert!(wire_defaults::take_start_hole(&world, Some("Setup1"), "EDM-W025", &src, &mut params), "the one hole in the slug");
    let OpParams::WireContour(w) = &params else { panic!("a Wire Contour") };
    assert_eq!(w.picks.start.first().map(|p| [p.xy.x, p.xy.y]), Some(at));
    h.execute(&world, CreateOperation::new(&world, "Die1", "EDM-W025", src, params).expect("the die"));
    h.execute(&world, GenerateOperation::new(&world, "Die1").expect("generates"));
    let op = model::find_by_name(&world, "Die1").expect("Die1");
    let path = model::toolpath_of(&world, &op).expect("a path");
    assert!(path.path.moves.iter().any(|m| (m.from.x - at[0]).hypot(m.from.y - at[1]) < 1e-6), "it threads at the hole");
}
