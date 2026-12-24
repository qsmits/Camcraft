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

/// The fixed pair is steel even after a stock change or an explicit reseat.
/// A library setup without a fixed pair keeps its above-jaws target (test above).
#[test]
fn bench_parallels_survive_stock_and_seat_and_reuse_in_either_order() {
    use crate::commands::SeatFixture;
    let ctx = Some("Setup1");
    for stock_first in [true, false] {
        let (world, mut h) = job(120., 60., 29.);
        let v = vise::size("125 mm").expect("vise").half_open();
        let ins = InsertVise::new(&world, &v, ctx, VisePlacement::FitStock).expect("vise");
        let name = ins.name().to_owned();
        h.execute(&world, ins);
        let stock = |dz, z| SetStock::new(&world, StockShape::Box { dx: 120., dy: 60., dz },
            Location { pos: Point3::new(0., 0., z), ..Location::default() }).expect("stock");
        let pair = Accessory::Parallels { height: 16., thickness: 8., length: 100., spacing: 44. };
        let fit = |above| AccessoryPlacement::FixedParallels { vise: name.clone(), above };
        if stock_first {
            h.execute(&world, stock(31., 0.));
        }
        let add = InsertAccessory::new(&world, &pair, ctx, fit(None)).expect("pair");
        h.execute(&world, add);
        if !stock_first {
            assert!((above(&world) - 5.).abs() < 1e-6);
            h.execute(&world, stock(31., 0.));
        }
        assert!((above(&world) - 7.).abs() < 1e-6);
        let stack = capture(&world, ctx).expect("fixed setup");
        assert_eq!(stack.parallels.as_ref(), Some(&pair));
        assert!(stack.fixed_parallels);
        h.execute(&world, stock(32., 2.));
        let seat = SeatFixture::new(&world, &name).expect("seat the lifted stock");
        h.execute(&world, seat);
        assert!((above(&world) - 8.).abs() < 1e-6);
        assert_eq!(capture(&world, ctx).expect("reseat").parallels.as_ref(), Some(&pair));
        assert!(h.undo(&world));
        assert!((above(&world) - 10.).abs() < 1e-6);
        assert!(h.redo(&world));
        assert!((above(&world) - 8.).abs() < 1e-6);

        let floor = AccessoryPlacement::ViseFloor { vise: name.clone() };
        h.execute(&world, InsertAccessory::new(&world, &pair, ctx, floor).expect("None"));
        assert!((above(&world) + 8.).abs() < 1e-6);
        assert!(capture(&world, ctx).expect("floor").parallels.is_none());
        assert!(h.undo(&world));
        assert!(capture(&world, ctx).expect("pair restored").fixed_parallels);
        assert!((above(&world) - 8.).abs() < 1e-6);

        let (next, mut history) = job(120., 60., 35.);
        history.execute(&next, plan(&next, ctx, &stack).expect("reuse"));
        assert!((above(&next) - 11.).abs() < 1e-6);
        assert_eq!(capture(&next, ctx).expect("reused").parallels, Some(pair));
    }
}

#[test]
fn bench_parallels_refuse_no_bite_too_little_bite_and_too_thick() {
    let (world, mut h) = job(120., 60., 29.);
    let v = vise::size("125 mm").expect("vise").half_open();
    let ins = InsertVise::new(&world, &v, Some("Setup1"), VisePlacement::FitStock).expect("vise");
    let name = ins.name().to_owned();
    h.execute(&world, ins);
    for (height, thickness) in [(45., 8.), (40., 8.), (39.5, 8.), (16., 31.)] {
        let pair = Accessory::Parallels { height, thickness, length: 100., spacing: 44. };
        let place = AccessoryPlacement::FixedParallels { vise: name.clone(), above: None };
        assert!(InsertAccessory::new(&world, &pair, Some("Setup1"), place).is_err(), "{pair:?}");
        assert_eq!(fixture::tagged(&world, Some("Setup1")).len(), 1);
    }
}

#[test]
fn bench_parallels_survive_project_and_library_without_a_personal_set() {
    let (world, mut h) = job(120., 60., 29.);
    let ctx = Some("Setup1");
    let vise = vise::size("125 mm").expect("vise").half_open();
    let ins = InsertVise::new(&world, &vise, ctx, VisePlacement::FitStock).expect("vise");
    let fit = AccessoryPlacement::FixedParallels { vise: ins.name().to_owned(), above: None };
    h.execute(&world, ins);
    let pair = Accessory::Parallels { height: 16., thickness: 8., length: 100., spacing: 44. };
    h.execute(&world, InsertAccessory::new(&world, &pair, ctx, fit).expect("pair"));
    let project = crate::project::save_text(&world).expect("save");
    let back = new_world();
    crate::project::open(&back, &project).expect("open");
    let stack = capture(&back, ctx).expect("capture reloaded");
    assert!(stack.fixed_parallels);
    assert_eq!(stack.parallels, Some(pair));
    let item = LibraryItem { name: stack.name(), note: None, kind: ItemKind::Setup(Box::new(stack)), fits: None };
    let lib = Library { items: vec![item], ..Library::default() };
    assert_eq!(lib.version(), 4);
    let saved = fixture_library::library_text(&lib).expect("library");
    assert_eq!(fixture_library::parse_library(&saved).expect("stack only"), lib);
}

#[test]
fn bench_parallels_turn_and_seat_refit_the_gap_without_resizing_the_pair() {
    use crate::commands::{BatchCommand, SeatFixture, accessory::preview, vise_refit::refits_after};
    use crate::fixture_library::ParallelSize;
    let ctx = Some("Setup1");
    let (world, mut h) = job(80., 60., 29.);
    let vise = vise::size("125 mm").expect("vise").half_open();
    let ins = InsertVise::new(&world, &vise, ctx, VisePlacement::FitStock).expect("vise");
    let name = ins.name().to_owned();
    h.execute(&world, ins);
    let size = ParallelSize { height: 16., thickness: 8., length: Some(100.) };
    let fit = AccessoryPlacement::FixedParallels { vise: name.clone(), above: None };
    h.execute(&world, InsertAccessory::new(&world, &size.accessory(), ctx, fit).expect("fit"));
    let check = |opening: f64| {
        let stack = capture(&world, ctx).expect("stack");
        assert!(stack.fixed_parallels);
        assert_eq!(stack.vise.opening, opening);
        assert_eq!(stack.parallels, Some(Accessory::Parallels { height: 16., thickness: 8., length: 100., spacing: opening - 16. }));
    };
    let change = |dx, dy| SetStock::new(&world, StockShape::Box { dx, dy, dz: 29. }, Location::default()).expect("stock");
    let turn = change(60., 80.);
    let mut steps = refits_after(&world, ctx, &turn).expect("turn");
    check(60.);
    steps.insert(0, Box::new(turn));
    h.execute(&world, BatchCommand::new("quarter turn", steps));
    check(80.);
    assert!(h.undo(&world));
    check(60.);
    h.execute(&world, change(80., 50.));
    let image = preview(&world, ctx, &name).expect("narrow stock");
    assert!(image.measure(ParallelSize { thickness: 26., ..size }).is_err());
    assert_eq!(image.measure(size).expect("thin pair"), (5., 34.));
    h.execute(&world, SeatFixture::new(&world, &name).expect("seat"));
    check(50.);
    assert!(h.undo(&world));
    check(60.);
}

#[test]
fn bench_parallels_leave_a_second_vises_pair_alone_on_replace_and_remove() {
    use crate::commands::accessory::pair_in;
    let (world, mut h) = job(100., 60., 29.);
    let ctx = Some("Setup1");
    let vise = vise::size("125 mm").expect("vise").half_open().with_opening(60.);
    let pair = Accessory::Parallels { height: 16., thickness: 8., length: 100., spacing: 44. };
    // An unused vise farther along the table already has a pair lying
    // on its floor. Only the working vise is to move under the stock.
    let at = |y| Location { pos: Point3::new(300., y, -16.), ..Location::default() };
    let spare = InsertVise::new(&world, &vise, ctx, VisePlacement::At(at(30.))).expect("spare vise");
    let unused = spare.name().to_owned();
    h.execute(&world, spare);
    h.execute(&world, InsertAccessory::new(&world, &pair, ctx, AccessoryPlacement::At(at(0.))).expect("loose pair"));
    let first = pair_in(&world, ctx, &unused).expect("spare pair");
    let active = InsertVise::new(&world, &vise, ctx, VisePlacement::FitStock).expect("active vise");
    let name = active.name().to_owned();
    h.execute(&world, active);
    let fit = || AccessoryPlacement::FixedParallels { vise: name.clone(), above: None };
    h.execute(&world, InsertAccessory::new(&world, &pair, ctx, fit()).expect("fixed"));
    let other = pair.clone().with_dim("height", 18.).expect("another height");
    h.execute(&world, InsertAccessory::new(&world, &other, ctx, fit()).expect("replace"));
    assert_eq!(pair_in(&world, ctx, &name).expect("second pair").1, other);
    let floor = AccessoryPlacement::ViseFloor { vise: name.clone() };
    h.execute(&world, InsertAccessory::new(&world, &pair, ctx, floor).expect("None"));
    assert_eq!(pair_in(&world, ctx, &unused), Some(first));
    assert_eq!(pair_in(&world, ctx, &name), None);
    assert!(h.undo(&world));
    assert_eq!(pair_in(&world, ctx, &name).expect("restored").1, other);
}

/// A second vise beside the part holds nothing: the jaw height of the setup and
/// the advice for Bottom stay those of the vise round the stock.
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
