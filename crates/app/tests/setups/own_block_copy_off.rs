//! #9249: the only cut of an earlier setup is in a pattern folder with copy 1 off.
//! The program cuts at the other copies, so the stock stands at copy 1 and is gone
//! at copy 2. The post was silent about the first, and must not refuse the second.
//! Gate map: covers app::operation::standing_way and app::posting::pattern.
//! Provenance: our own blocks, our own numbers (the rows of the issue).

use super::own_block_path::{OWN, face, held, post};
use super::own_block_probed::{carried, hold, job, low, posts};
use super::{Height, History, OpParams};
use camcraft_app::commands::{CreatePatternFolder, RegenerateProgram, SetPatternInstanceEnabled};
use camcraft_app::geo2d::Point2;
use camcraft_app::links::Links;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

const ROOM_BLOCK: StockShape = StockShape::Box { dx: 100.0, dy: 100.0, dz: 26.0 };
const LOW_BLOCK: StockShape = StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 };

/// Puts `member` in a folder of `count` copies along `dir`, with copy 1 on or off.
fn copied(world: &World, member: &str, dir: [f64; 3], (count, spacing): (u32, f64), first_on: bool) {
    let mut h = History::default();
    let kind = PatternKind::Linear { dir, count, spacing };
    let folder = CreatePatternFolder::new(world, &kind, PatternOrder::ByTool, &[member.to_owned()]).expect("folder");
    let name = folder.name().to_owned();
    h.execute(world, folder);
    if !first_on {
        h.execute(world, SetPatternInstanceEnabled::new(world, &name, 1, false).expect("copy 1 off"));
    }
    h.execute(world, RegenerateProgram::new(world));
}

/// The room of the issue at X35, or a small one at the other side of the block.
fn room(center: Point2, radius: f64) -> OpParams {
    OpParams::Circular {
        pass_start: Default::default(), links: Links::PLANAR, center, radius, vault: false, stepover: 2.0, stock_to_leave: 0.0,
        clearance_z: Height::fixed(31.0), retract_z: Some(Height::fixed(28.0)), top_z: Height::fixed(26.0), bottom_z: Height::fixed(20.0),
        stepdown: 4.0, feed: 1200.0, plunge_feed: 300.0, climb: true, entry: Entry3D::Helix, helix_radius: 1.0, tilt: None,
        picks: Default::default(),
    }
}

/// The slot of the issue, at `y`.
fn slot(y: f64) -> OpParams {
    OpParams::Slot {
        links: Links::PLANAR, a: Point2::new(31.0, y), b: Point2::new(39.0, y), width: 10.0, stock_to_leave: 0.0,
        clearance_z: Height::fixed(31.0), retract_z: Some(Height::fixed(22.0)), top_z: Height::fixed(20.0), bottom_z: Height::fixed(16.0),
        stepdown: 4.0, stepover: 1.6, feed: 1200.0, plunge_feed: 300.0, climb: true, entry: Entry3D::Helix, helix_radius: 1.0,
        blend_turns: false, blend_radius: None, tilt: None, extend_start: 0.0, extend_end: 0.0, floor_radius: 0.0, picks: Default::default(),
    }
}

/// Setup1 cuts the room at Y20, and at Y-20 too with `first_on`. Setup2 has the slot at `y`.
fn rooms(first_on: bool, second_cut: bool, y: f64) -> World {
    let mut first = vec![("Room", room(Point2::new(35.0, -20.0), 9.0))];
    if second_cut {
        first.push(("Other", room(Point2::new(-35.0, 0.0), 5.0)));
    }
    let world = job(vec![hold(ROOM_BLOCK, false, first), hold(LOW_BLOCK, false, vec![("Slot", slot(y))])]);
    copied(&world, "Room", [0.0, 1.0, 0.0], (2, 40.0), first_on);
    world
}

#[track_caller]
fn slot_is_held(world: &World) {
    let held = held(world);
    let text = "rapids at Z22 into stock that the setup before leaves standing to Z26";
    assert!(held.len() == 1 && held[0].contains("operation Slot: ") && held[0].contains(text), "{held:?}");
    let why = post(world).expect_err("4 mm of stock stand in the way");
    assert!(why.contains("Slot") && why.contains("Z26"), "{why}");
}

/// Rows 1, 3 and 5 of the issue, and row 7 of its pre-read: the slot in the room that copy 2 cut.
#[test]
fn a_slot_is_held_at_copy_1_that_is_off_and_not_at_copy_2() {
    slot_is_held(&rooms(false, false, -20.0));
    posts(&rooms(true, false, -20.0));
    slot_is_held(&rooms(false, true, -20.0));
    posts(&rooms(false, false, 20.0));
}

/// Row 2: the slot has the same two places. Copy 2 of it is in the room, so only copy 1 is held.
#[test]
fn a_slot_in_a_folder_too_is_held_at_its_own_place_only() {
    let world = rooms(false, false, -20.0);
    copied(&world, "Slot", [0.0, 1.0, 0.0], (2, 40.0), true);
    slot_is_held(&world);
}

/// The jobs of the review of PR #9233: copy 2 of the Face clears the block of Setup1 to Z14.
#[test]
fn stock_that_only_the_other_copies_clear_is_gone() {
    let cleared = || vec![("Face1", face(25.0, 14.0, None))];
    let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    for probed in [false, true] {
        for count in [2, 4] {
            let world = job(vec![hold(block.clone(), probed, cleared()), hold(OWN, false, low())]);
            copied(&world, "Face1", [1.0, 0.0, 0.0], (count, 1.0), false);
            posts(&world);
        }
    }
    // Setup1 is only probed, and Setup2 takes its stock and has the Face.
    let world = job(vec![hold(block, true, Vec::new()), carried(cleared()), hold(OWN, false, low())]);
    copied(&world, "Face1", [1.0, 0.0, 0.0], (2, 1.0), false);
    posts(&world);
}
