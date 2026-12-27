//! Slice 42e pins: a set-up saved from one setup adds to another stock in
//! one undo step; the vise follows the new stock and the parallels keep the
//! stock's top at the saved height over the jaws; a stack round-trips the
//! library file.

use super::plan;
use crate::accessory::Accessory;
use crate::commands::{AccessoryPlacement, CreateSetup, History, ImportModel, InsertAccessory, InsertVise, SetStock, VisePlacement};
use crate::fixture_library::{self, ItemKind, Library, LibraryItem, SetupStack, capture};
use crate::geometry::{Point3, cube};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::world::new_world;
use crate::{fixture, model, vise, vise_jaws};

fn job(dx: f64, dy: f64, dz: f64) -> (flecs_ecs::prelude::World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(dx, dy, dz))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz }, Location::default()).expect("stock"));
    (world, h)
}

fn above(world: &flecs_ecs::prelude::World) -> f64 {
    let top = model::stock_world_aabb_for(world, Some("Setup1")).expect("stock").max.z;
    top - vise_jaws::jaw_top_z(world, Some("Setup1")).expect("jaws")
}

/// The 125 mm vise with parallels, the stock 8 mm over the jaws.
fn saved() -> SetupStack {
    let (world, mut h) = job(150.0, 100.0, 20.0);
    let v = vise::size("125 mm").expect("125").half_open();
    let ins = InsertVise::new(&world, &v, Some("Setup1"), VisePlacement::FitStock).expect("vise");
    let name = ins.name().to_owned();
    h.execute(&world, ins);
    let par = Accessory::default_of("parallels").expect("parallels");
    h.execute(&world, InsertAccessory::new(&world, &par, Some("Setup1"), AccessoryPlacement::UnderStockInVise { vise: name, above: 8.0 }).expect("parallels"));
    let stack = capture(&world, Some("Setup1")).expect("captured");
    assert!((stack.above_jaws.expect("a seat") - 8.0).abs() < 1e-6, "the seat is read back: {:?}", stack.above_jaws);
    stack
}

#[test]
fn a_saved_set_up_follows_a_new_stock_and_keeps_its_seat_in_one_undo_step() {
    let stack = saved();
    let (world, mut h) = job(120.0, 90.0, 30.0);
    let batch = plan(&world, Some("Setup1"), &stack).expect("plan");
    assert!(fixture::tagged(&world, Some("Setup1")).is_empty(), "planning writes nothing");
    h.execute(&world, batch);
    assert_eq!(fixture::tagged(&world, Some("Setup1")).len(), 2, "the vise and the parallels");
    assert!((above(&world) - 8.0).abs() < 1e-6, "the stock's top 8 over the jaws: {}", above(&world));
    let opening = fixture::tagged(&world, Some("Setup1")).iter().find_map(|(_, e)| fixture::def_of(&world, e)?.vise).map(|v| v.opening);
    assert!(opening.is_some_and(|o| (o - 90.0).abs() < 1e-6), "the jaws close on the new stock: {opening:?}");
    assert!(h.undo(&world));
    assert!(fixture::tagged(&world, Some("Setup1")).is_empty(), "one undo takes the stack back");
}

#[test]
fn a_set_up_round_trips_the_library_file_and_a_bad_one_is_refused() {
    let stack = saved();
    let lib = Library { fixtures: vec![], items: vec![LibraryItem { name: stack.name(), note: None, kind: ItemKind::Setup(Box::new(stack.clone())), fits: None }], ..Library::default() };
    let text = fixture_library::library_text(&lib).expect("written");
    assert!(text.contains("\"kind\":\"setup\""), "{text}");
    let back = fixture_library::parse_library(&text).expect("reads");
    assert_eq!(back.items, lib.items);
    assert_eq!(fixture_library::library_text(&back).expect("again"), text, "byte-stable");
    let mut bad = stack.clone();
    bad.above_jaws = Some(-1.0);
    assert!(bad.check().is_err());
    bad.parallels = None;
    assert!(bad.check().expect_err("a seat without parallels").contains("needs parallels"));
}

#[test]
fn a_setup_without_a_vise_has_nothing_to_save() {
    let (world, _h) = job(100.0, 100.0, 20.0);
    assert!(capture(&world, Some("Setup1")).expect_err("no vise").contains("no built-in vise"));
}

#[test]
fn the_jaws_that_count_are_those_of_the_vise_round_the_stock() {
    let (world, mut h) = job(64.0, 54.0, 30.0);
    let v = vise::size("125 mm").expect("125").half_open();
    let first = InsertVise::new(&world, &v, Some("Setup1"), VisePlacement::FitStock).expect("vise");
    h.execute(&world, first);
    let own = vise_jaws::jaw_top_z(&world, Some("Setup1")).expect("jaws");
    let second = InsertVise::new(&world, &v, Some("Setup1"), VisePlacement::FitStock).expect("second vise");
    let e = second.name().to_owned();
    h.execute(&world, second);
    let e = model::find_by_name(&world, &e).expect("placed");
    let mut at = model::transform_of(&world, &e).expect("pose");
    (at.pos.x, at.pos.z) = (at.pos.x + 170.0, at.pos.z + 16.0);
    model::set_transform(&world, &e, at);
    assert_eq!(vise_jaws::jaw_top_z(&world, Some("Setup1")), Some(own), "the one beside the part does not count");
    // Round the stock again: the higher one counts.
    at.pos.x -= 170.0;
    model::set_transform(&world, &e, at);
    let both = vise_jaws::jaw_top_z(&world, Some("Setup1")).expect("jaws");
    assert!((both - own - 16.0).abs() < 1e-6, "{both} over {own}");
}
