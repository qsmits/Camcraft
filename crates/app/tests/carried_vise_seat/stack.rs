//! #8387 point 1: "Seat on the stock" takes along what the vise stands on, or
//! says why that stays. The part is 60 x 48 x 27 in a 64 x 53.72 x 29 block,
//! faced and turned over: its real seat is Z 0, the raw block started at Z -2.
//! Provenance: our own fixtures over plain vise practice (a vise on a subplate or a riser).

use super::*;
use camcraft_app::commands::{MoveFixture, PlaceOnPlate};
use camcraft_app::fixture_stack;
use camcraft_app::plate::{MountAt, PlateParams};

#[path = "stack_spare.rs"]
mod spare;
#[path = "stack_stays.rs"]
mod stays;
#[path = "stack_words.rs"]
mod words;

type Job = (World, History);

const SMALL: &str = "12 x 12 in";
const IN12: f64 = 12.0 * 25.4;
/// 12 in along X, 20 in along Y: a bolted vise fits.
const DEEP: (f64, f64) = (IN12, 20.0 * 25.4);

/// The height of the vise under its floor.
fn base() -> f64 {
    low_vise(12.0).base_height
}

/// A plate of `length` by `width` with its top at `top`; its name.
fn plate_in(j: &mut Job, (length, width): (f64, f64), top: f64) -> String {
    let params = PlateParams { length, width, ..plate::preset(SMALL).expect("preset").params() };
    let cmd = InsertPlate::new(&j.0, &params, Some("Setup2"), PlatePlacement::At(at(-150.0, -150.0, top))).expect("plate");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    name
}

fn add(j: &mut Job, a: &Accessory, to: Location) -> String {
    let cmd = InsertAccessory::new(&j.0, a, Some("Setup2"), AccessoryPlacement::At(to)).expect("accessory");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    name
}

fn mesh(j: &mut Job, name: &str, boxes: &[(Point3, Point3)]) {
    let t: Vec<Triangle> = boxes.iter().flat_map(|(a, b)| cube(*a, *b).facets.to_vec()).collect();
    j.1.execute(&j.0, ImportModel::from_mesh(name, Mesh::from_facets(t)));
    j.1.execute(&j.0, TagFixture::new(&j.0, name, Some("Setup2")).expect("tag"));
}

/// The faced job with the vise at `z` on a plate, and a cut over its jaws.
fn on_a_plate(sides: bool, z: f64) -> (Job, String, String) {
    on_a((IN12, IN12), sides, z)
}

fn on_a(size: (f64, f64), sides: bool, z: f64) -> (Job, String, String) {
    let (world, mut h) = job(sides, Some(AlignPreset::FlipX));
    let p = low_vise(12.0).with_opening(53.72);
    let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::At(at(0.0, 26.86, z))).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 20.0));
    let mut j = (world, h);
    let plate = plate_in(&mut j, size, z - base());
    assert!(gaps(&j.0).is_empty(), "the vise stands on the plate: {:?}", gaps(&j.0));
    (j, vise, plate)
}

/// The vise bolted to the plate, which then went to the place that puts the vise at `to`.
fn bolt(j: &mut Job, vise: &str, plate: &str, to: Point3) {
    let rows = ('A'..='T').flat_map(|r| (1..=12).map(move |c| format!("{r}{c}")));
    let mut on = rows.filter_map(|h| PlaceOnPlate::new(&j.0, vise, plate, MountAt::Hole(h), 0.0).ok());
    let on = on.next().expect("a hole that takes it");
    j.1.execute(&j.0, on);
    let (v, p) = (pose(&j.0, vise), pose(&j.0, plate));
    let there = at(p.x + to.x - v.x, p.y + to.y - v.y, p.z + to.z - v.z);
    j.1.execute(&j.0, MoveFixture::new(&j.0, plate, there).expect("move"));
    assert!(near(pose(&j.0, vise).y, to.y) && near(pose(&j.0, vise).z, to.z), "{:?}", pose(&j.0, vise));
}

fn mounted(world: &World, name: &str) -> Option<String> {
    fixture::def_of(world, &model::find_by_name(world, name).expect(name)).and_then(|d| d.plate.mount).map(|m| m.plate)
}

/// A machine whose table has its top at `z`.
fn table_at(world: &World, z: f64) {
    table_from(world, -2000.0, z);
}

/// The same table, from `x` on.
fn table_from(world: &World, x: f64, z: f64) {
    use camcraft_app::machine::{self, AxisLimits, Machine};
    let axis = |n: &str, low: f64| AxisLimits { name: n.into(), travel: Some((low, 2000.0)), ..Default::default() };
    let m = Machine { model: "Bench".into(), axes: vec![axis("X", x), axis("Y", -2000.0), axis("Z", z)], ..Default::default() };
    machine::set(world, "bench.mch", Some(&m));
}

fn gaps(world: &World) -> Vec<String> {
    fixture_stack::stack_problems(world)
}

/// Seats `vise`; what moved.
fn seat_it(j: &mut Job, vise: &str) -> Vec<String> {
    let cmd = SeatFixture::new(&j.0, vise).expect("seats");
    let mut moved = cmd.moved().to_vec();
    moved.sort();
    j.1.execute(&j.0, cmd);
    moved
}

fn names(of: &[&str]) -> Vec<String> {
    let mut all: Vec<String> = of.iter().map(|n| (*n).to_owned()).collect();
    all.sort();
    all
}

#[test]
fn the_plate_under_the_vise_goes_up_with_it_in_one_undo_step() {
    let (mut j, vise, plate) = on_a_plate(false, -2.0);
    let moved = seat_it(&mut j, &vise);
    assert!(near(pose(&j.0, &vise).z, 0.0) && near(pose(&j.0, &plate).z, -base()), "{:?}", pose(&j.0, &plate));
    assert_eq!(moved, names(&[&vise, &plate]));
    assert!(posting::verification_gate(&j.0).is_empty(), "{:?}", posting::verification_gate(&j.0));
    assert!(j.1.undo(&j.0));
    assert!(near(pose(&j.0, &vise).z, -2.0) && near(pose(&j.0, &plate).z, -2.0 - base()), "one undo step");
    assert!(j.1.redo(&j.0));
    assert!(near(pose(&j.0, &plate).z, -base()) && gaps(&j.0).is_empty());
}

#[test]
fn a_stack_goes_up_down_to_its_lowest_fixture_with_what_stands_on_it() {
    let (mut j, vise, plate) = on_a_plate(false, -2.0);
    let under = pose(&j.0, &plate).z - plate::preset(SMALL).expect("preset").params().thickness;
    mesh(&mut j, "Riser", &[(Point3::new(-150.0, -150.0, under - 40.0), Point3::new(150.0, 150.0, under))]);
    // A block that waits on the riser, far from the part, beside the plate.
    mesh(&mut j, "Lowest", &[(Point3::new(-200.0, -200.0, under - 60.0), Point3::new(300.0, 200.0, under - 40.0))]);
    let block = add(&mut j, &Accessory::Block { length: 20.0, width: 20.0, height: 25.0 }, at(250.0, 0.0, under - 40.0));
    assert!(gaps(&j.0).is_empty(), "{:?}", gaps(&j.0));
    let was = pose(&j.0, &block).z;
    let moved = seat_it(&mut j, &vise);
    assert_eq!(moved, names(&[&vise, &plate, "Riser", "Lowest", &block]));
    assert!(near(pose(&j.0, "Lowest").z, 2.0) && near(pose(&j.0, &block).z, was + 2.0));
    assert!(gaps(&j.0).is_empty(), "{:?}", gaps(&j.0));
}

#[test]
fn a_bolted_vise_keeps_its_place_on_the_plate() {
    for sides in [false, true] {
        let (mut j, vise, plate) = on_a(DEEP, sides, -2.0);
        bolt(&mut j, &vise, &plate, Point3::new(0.0, 26.86, -2.0));
        let was = pose(&j.0, &plate);
        let moved = seat_it(&mut j, &vise);
        let now = pose(&j.0, &plate);
        assert_eq!(moved, names(&[&vise, &plate]));
        assert_eq!(mounted(&j.0, &vise).as_deref(), Some(plate.as_str()), "sides milled: {sides}");
        // Closing on the milled sides brings the fixed jaw, and the plate it is bolted to, to Y 24.
        let y = if sides { -2.86 } else { 0.0 };
        assert!(near(now.z - was.z, 2.0) && near(now.y - was.y, y), "{was:?} {now:?}");
        assert!(gaps(&j.0).is_empty(), "{:?}", gaps(&j.0));
        assert!(j.1.undo(&j.0));
        assert!(mounted(&j.0, &vise).is_some() && near(pose(&j.0, &plate).z, was.z));
    }
}

#[test]
fn jaws_that_only_close_leave_the_plate() {
    let (mut j, vise, plate) = on_a_plate(true, 0.0);
    let was = pose(&j.0, &plate);
    assert_eq!(seat_it(&mut j, &vise), names(&[&vise]));
    assert!(near(pose(&j.0, &plate).z, was.z) && gaps(&j.0).is_empty());
}

#[test]
fn a_bolted_vise_keeps_its_hole_when_its_jaws_only_close() {
    let (mut j, vise, plate) = on_a(DEEP, true, 0.0);
    bolt(&mut j, &vise, &plate, Point3::new(0.0, 26.86, 0.0));
    let was = pose(&j.0, &plate);
    assert_eq!(seat_it(&mut j, &vise), names(&[&vise, &plate]));
    let now = pose(&j.0, &plate);
    assert!(near(now.y - was.y, -2.86) && near(now.z, was.z) && near(now.x, was.x), "{was:?} {now:?}");
    assert_eq!(mounted(&j.0, &vise).as_deref(), Some(plate.as_str()));
}

#[test]
fn a_stack_goes_down_where_the_machine_states_its_table() {
    let (mut j, vise, plate) = on_a_plate(false, 3.0);
    table_at(&j.0, -500.0);
    let moved = seat_it(&mut j, &vise);
    assert_eq!(moved, names(&[&vise, &plate]));
    assert!(near(pose(&j.0, &vise).z, 0.0) && near(pose(&j.0, &plate).z, -base()));
    assert!(gaps(&j.0).is_empty(), "{:?}", gaps(&j.0));
}

#[test]
fn mcp_names_every_fixture_that_moves() {
    let (j, vise, plate) = on_a_plate(false, -2.0);
    let mut server = camcraft_app::mcp::Server::new();
    let dir = std::env::temp_dir().join(format!("camcraft-seat-stack-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("seat.camproj");
    std::fs::write(&file, project::save_text(&j.0).expect("save")).expect("write");
    let mut call = |tool: &str, args: serde_json::Value| {
        let msg = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } });
        server.handle(&msg).expect("a reply")["result"].clone()
    };
    let _ = call("open_project", serde_json::json!({ "path": file }));
    let got = call("seat_fixture", serde_json::json!({ "name": vise }));
    let body = &got["structuredContent"];
    let moved: Vec<&str> = body["moved"].as_array().into_iter().flatten().filter_map(|n| n.as_str()).collect();
    assert!(moved.contains(&plate.as_str()) && moved.contains(&vise.as_str()), "{got}");
    assert!(body["left_behind"].is_null(), "{got}");
    let _ = std::fs::remove_dir_all(&dir);
}
