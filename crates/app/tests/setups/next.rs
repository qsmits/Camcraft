//! Flow v2 4.1: `add_next` makes the clamping after the last one - its stock
//! is what the setup before leaves, its work offset the next free one of its
//! machine, its work zero not placed - in one undo step.
//! Gate map: covers app::commands::setup::next.
//! Provenance: our own tests over our own document model.

use camcraft_app::commands::setup::next::add_next;
use camcraft_app::commands::{AlignPartToSetup, CreateSetup, History, SetSetupWorkOffset, SetStock, SetWcsOrigin};
use camcraft_app::geometry::Point3;
use camcraft_app::machine::Machine;
use camcraft_app::machine::library::{builtins, read_for_assign};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use camcraft_app::{setup, setup_align, setup_mount};
use flecs_ecs::prelude::World;

fn shipped(name: &str) -> (String, Machine) {
    let entry = builtins().into_iter().find(|e| e.name == name).expect("a shipped machine");
    read_for_assign(&entry.source).expect("it reads")
}

/// Setup1 with a block and a placed zero.
fn one_setup() -> (World, History) {
    let (world, mut history) = (new_world(), History::default());
    history.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let block = StockShape::Box { dx: 60.0, dy: 40.0, dz: 20.0 };
    history.execute(&world, SetStock::new(&world, block, super::at(0.0, 0.0, 0.0)).expect("a block"));
    history.execute(&world, SetWcsOrigin::new(&world, super::at(0.0, 0.0, 20.0)).expect("a zero"));
    (world, history)
}

#[test]
fn the_next_setup_takes_the_stock_as_left_the_next_offset_and_no_zero() {
    let (world, mut history) = one_setup();
    let made = add_next(&world, &mut history, None).expect("Setup2");
    assert_eq!((made.name.as_str(), made.from.as_str()), ("Setup2", "Setup1"));
    assert_eq!((&made.own_stock, &made.offset_refused), (&None, &None));
    assert_eq!(setup::active(&world).as_deref(), Some("Setup2"));
    assert_eq!(setup_stock::stored(&world, "Setup2"), Some(StockSource::FromPrevious), "picked, not only implied");
    assert_eq!(setup::wcs_slot(&world, Some("Setup2")), 1, "the next free offset");
    assert!(setup::wcs_entity(&world, Some("Setup2")).is_none(), "nobody placed its zero");
    let block = |name: &str| setup_stock::effective_stock_aabb(&world, Some(name)).map(|b| (b.min.z, b.max.z));
    assert_eq!(block("Setup2"), block("Setup1"), "the block reaches it");

    // The third one goes after the second, whichever setup is active, and
    // leaves out an offset that somebody took.
    history.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(2)).expect("offset 3"));
    history.execute(&world, camcraft_app::commands::ActivateSetup::new(&world, Some("Setup1")).expect("active"));
    let third = add_next(&world, &mut history, None).expect("Setup3");
    assert_eq!(third.from, "Setup2");
    assert_eq!(setup::wcs_slot(&world, Some("Setup3")), 1);

    history.undo(&world);
    assert_eq!(setup::names(&world), ["Setup1", "Setup2"], "one undo step");
    history.redo(&world);
    assert_eq!(setup_stock::stored(&world, "Setup3"), Some(StockSource::FromPrevious));
}

#[test]
fn a_part_that_the_setup_before_holds_turned_starts_turned() {
    let (world, mut history) = one_setup();
    let rot = setup_align::rotation_from_angles([90.0, 0.0, 0.0]).expect("a quarter turn");
    let turned = setup_align::about_centre(rot, Point3::new(0.0, 0.0, 0.0));
    history.execute(&world, AlignPartToSetup::new(&world, "Setup1", turned).expect("turned"));
    let made = add_next(&world, &mut history, None).expect("Setup2");
    assert!(setup_stock::same_hold(&world, "Setup1", &made.name), "the user turns it from there");
    assert!(setup_align::stored(&world, "Setup2").is_some());
}

#[test]
fn a_setup_on_another_machine_says_that_it_has_a_copy_of_the_stock() {
    let (world, mut history) = one_setup();
    let before = setup_mount::machine_of(&world, Some("Setup1"));
    let made = add_next(&world, &mut history, Some(shipped("Sodick ALC400G"))).expect("Setup2");
    let why = made.own_stock.expect("the carry does not cross machines");
    assert!(why.contains("Setup1") && why.contains("Setup2"), "{why}");
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::Own), "never a carry that is refused");
    assert!(setup::stock_entity(&world, Some("Setup2")).is_some(), "the copy of the block");
    assert_eq!(setup::wcs_slot(&world, Some("Setup2")), 0, "another machine has its own table of offsets");
    assert_eq!(setup_mount::kind_of_setup(&world, Some("Setup2")), camcraft_app::machine::Kind::WireEdm);
    assert_eq!(setup_mount::machine_of(&world, Some("Setup1")), before, "the first setup keeps its machine");
    history.undo(&world);
    assert_eq!(setup::names(&world), ["Setup1"]);
}

#[test]
fn a_document_without_a_setup_names_its_first_one_in_the_same_step() {
    let (world, mut history) = (new_world(), History::default());
    let made = add_next(&world, &mut history, None).expect("Setup2");
    assert_eq!((made.from.as_str(), setup::names(&world).len()), ("Setup1", 2));
    history.undo(&world);
    assert!(setup::names(&world).is_empty());
}

/// A copy of a proposed block asks for no second confirmation while the setup
/// takes what the one before leaves; on another machine the copy is cut, so
/// the question stays.
#[test]
fn a_carried_setup_does_not_ask_for_its_unused_copy_of_a_proposed_block() {
    use camcraft_app::stock_proposal;
    let (world, mut history) = (new_world(), History::default());
    history.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let cube = camcraft_app::geometry::cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 30.0, 10.0));
    history.execute(&world, camcraft_app::commands::ImportModel::from_mesh("part", cube));
    history.execute(&world, stock_proposal::propose(&world, 2.0).expect("a block around the part"));
    assert!(stock_proposal::of_setup(&world, Some("Setup1")));
    let second = add_next(&world, &mut history, None).expect("Setup2");
    assert!(!stock_proposal::of_setup(&world, Some(&second.name)));
    let third = add_next(&world, &mut history, Some(shipped("Sodick ALC400G"))).expect("Setup3");
    assert_eq!(third.from, "Setup2");
    history.undo(&world);
    history.undo(&world);
    let other = add_next(&world, &mut history, Some(shipped("Sodick ALC400G"))).expect("Setup2 on the wire machine");
    assert!(stock_proposal::of_setup(&world, Some(&other.name)), "nobody confirmed the block that it cuts");
}
