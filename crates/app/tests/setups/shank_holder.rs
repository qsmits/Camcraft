//! Workholding slice 42k: a part on the end of a shank. The holder stands
//! with the shank's end under the middle of the stock; block, shank and key
//! are steel that the post gate reads; a longer shank lowers the block and
//! leaves the part; a turn of the key turns the part and the stock and
//! leaves the block; nothing of it touches the work zero or the program.
//!
//! Gate map: covers app::accessory::shank, app::commands::shank_turn,
//! app::commands::vise_refit, app::commands::accessory.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::{Accessory, ShankHolder};
use camcraft_app::commands::vise_turn_place::part_turn;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    InsertAccessory, MoveFixture, SetAccessory, SetStock, shank_turn, vise_refit,
};
use camcraft_app::geometry::{Aabb, IDENTITY_Q, Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_turn::TurnPivot;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::{fixture, model, posting, project};

const HOLDER: &str = "Shank holder";

/// A 30 x 20 x 12 part in Setup1, its stock the same box, at (100, 50, 7).
fn job() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let lo = Point3::new(100.0, 50.0, 7.0);
    h.execute(&world, ImportModel::from_mesh("part", cube(lo, Point3::new(130.0, 70.0, 19.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    // A stock box stands centred on its place.
    let at = Location { pos: Point3::new(115.0, 60.0, 7.0), rot: IDENTITY_Q };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 30.0, dy: 20.0, dz: 12.0 }, at).expect("stock"));
    (world, h)
}

fn stock(world: &World) -> Aabb {
    model::stock_world_aabb_for(world, Some("Setup1")).expect("stock")
}

fn place(world: &World, h: &mut History, holder: ShankHolder) {
    let cmd = InsertAccessory::new(world, &Accessory::ShankHolder(holder), Some("Setup1"), AccessoryPlacement::OnStock).expect("fits");
    assert_eq!(cmd.name(), HOLDER);
    h.execute(world, cmd);
}

fn holder(world: &World) -> ShankHolder {
    let e = model::find_by_name(world, HOLDER).expect("placed");
    match fixture::def_of(world, &e).and_then(|d| d.accessory) {
        Some(Accessory::ShankHolder(h)) => h,
        other => panic!("a shank holder, not {other:?}"),
    }
}

fn pose(world: &World) -> Location {
    let e = model::find_by_name(world, HOLDER).expect("placed");
    model::transform_of(world, &e).unwrap_or_default()
}

fn steel(world: &World) -> Aabb {
    let e = model::find_by_name(world, HOLDER).expect("placed");
    model::entity_world_aabb(world, &e).expect("a box")
}

/// The seat: the middle of the stock's underside, whatever the origin.
fn assert_seated(world: &World) {
    let (s, at) = (stock(world), pose(world).pos);
    let want = [0.5 * (s.min.x + s.max.x), 0.5 * (s.min.y + s.max.y), s.min.z];
    for (got, want) in [at.x, at.y, at.z].into_iter().zip(want) {
        assert!((got - want).abs() < 1e-6, "{at:?} is not under {s:?}");
    }
    assert!(shank_turn::seated(world, Some("Setup1"), &pose(world)));
}

#[test]
fn the_shank_ends_under_the_middle_of_the_stock_and_a_longer_shank_lowers_the_block() {
    let (world, mut h) = job();
    place(&world, &mut h, ShankHolder::generic());
    assert_seated(&world);
    let before = stock(&world);
    let b = steel(&world);
    assert!((b.max.z - 7.0).abs() < 1e-9 && (b.min.z - (7.0 - 110.0)).abs() < 1e-9, "60 of shank, 50 of block: {b:?}");
    h.execute(&world, SetAccessory::new(&world, HOLDER, Accessory::ShankHolder(ShankHolder { shank_length: 75.5, ..holder(&world) })).expect("longer"));
    let b = steel(&world);
    assert!((b.max.z - 7.0).abs() < 1e-9 && (b.min.z - (7.0 - 125.5)).abs() < 1e-9, "the block goes down: {b:?}");
    assert_eq!(format!("{:?}", stock(&world)), format!("{before:?}"), "the part stands where it stood");
    assert!(h.undo(&world));
    assert_eq!(holder(&world), ShankHolder::generic(), "one undo step");
    assert!(h.undo(&world));
    assert!(model::find_by_name(&world, HOLDER).is_none());
}

#[test]
fn a_bad_figure_is_refused_by_name() {
    let good = ShankHolder::generic();
    let refused = |s: ShankHolder, says: &str| {
        let why = Accessory::ShankHolder(s).mesh().expect_err(says);
        assert!(why.contains(says), "{why:?} should say {says:?}");
    };
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e9] {
        refused(ShankHolder { shank_length: bad, ..good }, "shank length");
        refused(ShankHolder { shank_diameter: bad, ..good }, "shank diameter");
        refused(ShankHolder { key_size: bad, ..good }, "key size");
        refused(ShankHolder { block_height: bad, ..good }, "block height");
    }
    refused(ShankHolder { shank_diameter: 79.0, ..good }, "must be less than the block's 80.000 mm side");
    refused(ShankHolder { key_size: 61.0, ..good }, "must not be more than the shank length");
    refused(ShankHolder { key_positions: 3, ..good }, "key positions must be 1, 2 or 4");
    refused(ShankHolder { key_positions: 0, ..good }, "key positions must be 1, 2 or 4");
    refused(ShankHolder { key_positions: 2, key_turn: 90, ..good }, "is not one that its key permits");
    refused(ShankHolder { key_turn: 45, ..good }, "is not one that its key permits");
    refused(ShankHolder { key_turn: 360, ..good }, "is not one that its key permits");
    let world = new_world();
    let why = InsertAccessory::new(&world, &Accessory::ShankHolder(good), None, AccessoryPlacement::OnStock).err().map(|e| e.to_string());
    assert!(why.as_deref().is_some_and(|w| w.contains("no stock yet")), "{why:?}");
}

/// The key stands beside the shank at its turn, on the block's top face.
#[test]
fn the_key_is_drawn_at_the_turn_of_the_shank() {
    for (turn, side) in [(0, [1.0, 0.0]), (90, [0.0, 1.0]), (180, [-1.0, 0.0]), (270, [0.0, -1.0])] {
        let s = ShankHolder { key_turn: turn, ..ShankHolder::generic() };
        // The key's own vertices: at its top, 4 mm over the block's face.
        let key: Vec<Point3> = s.solid().iter().flat_map(|t| [t.a, t.b, t.c]).filter(|p| (p.z + 56.0).abs() < 1e-9).collect();
        let far = key.iter().map(|p| p.x * side[0] + p.y * side[1]).fold(f64::MIN, f64::max);
        let near = key.iter().map(|p| p.x * side[0] + p.y * side[1]).fold(f64::MAX, f64::min);
        assert!(near >= 10.0 && (far - near - 4.0).abs() < 1e-9, "{turn}: {near}..{far}");
    }
}

/// A turn of the key turns the part and its stock, one undo step; the block
/// keeps its place under the part and does not turn.
#[test]
fn a_turn_of_the_key_turns_the_part_and_not_the_block() {
    let (world, mut h) = job();
    // An off-square block, so a turned block would show.
    place(&world, &mut h, ShankHolder { block_length: 100.0, ..ShankHolder::generic() });
    let was = (format!("{:?}", stock(&world)), format!("{:?}", steel(&world)));
    let batch = shank_turn::plan(&world, HOLDER, 90).expect("plan");
    assert_eq!((format!("{:?}", stock(&world)), format!("{:?}", steel(&world))), was, "planning writes nothing");
    h.execute(&world, batch);
    let s = stock(&world);
    assert!((s.max.x - s.min.x - 20.0).abs() < 1e-6 && (s.max.y - s.min.y - 30.0).abs() < 1e-6, "the stock turned: {s:?}");
    assert_eq!((part_turn(&world, "Setup1"), holder(&world).key_turn), (Some(90), 90));
    assert_seated(&world);
    let b = steel(&world);
    assert!((b.max.x - b.min.x - 100.0).abs() < 1e-6 && (b.max.y - b.min.y - 80.0).abs() < 1e-6, "the block did not: {b:?}");
    h.execute(&world, shank_turn::plan(&world, HOLDER, 0).expect("back"));
    assert_eq!((part_turn(&world, "Setup1"), holder(&world).key_turn), (Some(0), 0), "back is a turn of -90");
    assert!(h.undo(&world));
    assert!(h.undo(&world));
    assert_eq!((format!("{:?}", stock(&world)), format!("{:?}", steel(&world))), was, "each turn is one undo step");
    assert_eq!(holder(&world).key_turn, 0);
}

#[test]
fn a_turn_that_cannot_be_is_refused_by_name() {
    let (world, mut h) = job();
    place(&world, &mut h, ShankHolder { key_positions: 2, ..ShankHolder::generic() });
    let refused = |world: &World, turn: u32, says: &str| {
        let why = shank_turn::plan(world, HOLDER, turn).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(why.contains(says), "{why:?} should say {says:?}");
    };
    refused(&world, 90, "permits 0° and 180°, not 90°");
    refused(&world, 0, "stands at 0° already");
    refused(&world, u32::MAX, "not 4294967295°");
    // Off the middle of the stock the part would not turn about the shank.
    let at = pose(&world);
    h.execute(&world, MoveFixture::new(&world, HOLDER, Location { pos: Point3::new(at.pos.x + 5.0, at.pos.y, at.pos.z), rot: at.rot }).expect("move"));
    refused(&world, 180, "seat it under the stock first");
    assert!(h.undo(&world));
    let half = std::f64::consts::FRAC_1_SQRT_2;
    h.execute(&world, MoveFixture::new(&world, HOLDER, Location { pos: at.pos, rot: [half, 0.0, 0.0, half] }).expect("tilt"));
    refused(&world, 180, "does not stand upright");
}

/// The Stock group's own turn of the part keeps a seated holder under the
/// stock and leaves one that the user placed elsewhere.
#[test]
fn the_parts_own_turn_keeps_a_seated_holder_under_the_stock() {
    let (world, mut h) = job();
    place(&world, &mut h, ShankHolder::generic());
    let turn = AlignPartToSetup::turn_by(&world, "Setup1", [0.0, 0.0, 90.0], TurnPivot::WcsOrigin).expect("turn");
    let refits = vise_refit::refits_after(&world, Some("Setup1"), &turn).expect("refits");
    assert_eq!(refits.len(), 1, "one move");
    h.execute(&world, turn);
    assert!(!shank_turn::seated(&world, Some("Setup1"), &pose(&world)), "the part went about the origin");
    for r in &refits {
        r.apply(&world);
    }
    assert_seated(&world);
    assert_eq!(holder(&world).key_turn, 0, "the part was bolted on another way: the key did not turn");
    for r in refits.iter().rev() {
        r.invert(&world);
    }
    let next = AlignPartToSetup::turn_by(&world, "Setup1", [0.0, 0.0, 90.0], TurnPivot::PartCentre).expect("turn");
    assert!(vise_refit::refits_after(&world, Some("Setup1"), &next).expect("refits").is_empty(), "one that stands elsewhere stays");
}

/// The Face of the stock at `cut`, generated.
fn face(world: &World, h: &mut History, name: &str, cut: f64) {
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(cut),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(world, AddTool::new(world, "EM-0400-2FL", tool).expect("tool"));
    h.execute(world, CreateOperation::new(world, name, "EM-0400-2FL", SrcRef::Stock, params).expect("op"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

/// A second setup that takes what the first leaves: the shank stands under
/// the machined stock (2 mm faced off, then flipped), not under the raw
/// block; without that stock it is refused, never seated on the block.
#[test]
fn in_a_carried_setup_the_shank_stands_under_the_machined_stock() {
    let (world, mut h) = job();
    face(&world, &mut h, "Top", 17.0);
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
    let came = setup_stock::incoming(&world, "Setup2").expect("machined stock");
    let raw = model::stock_world_aabb_for(&world, Some("Setup2")).expect("its own block");
    let cmd = InsertAccessory::new(&world, &Accessory::ShankHolder(ShankHolder::generic()), Some("Setup2"), AccessoryPlacement::OnStock).expect("fits");
    let z = cmd.location().pos.z;
    assert!((z - came.min[2]).abs() < 1e-9, "under the stock that came: {z} {came:?}");
    assert!((z - raw.min.z).abs() > 1.0, "not under the raw block: {z} {raw:?}");
    h.execute(&world, cmd);
    h.execute(&world, shank_turn::plan(&world, HOLDER, 90).expect("turn"));
    assert!(shank_turn::seated(&world, Some("Setup2"), &pose(&world)), "still under it after a turn of the key");
}

/// A face pass over the stock at `cut`, whether the post gate stops it for
/// striking the holder.
fn struck(cut: f64, with: Option<ShankHolder>) -> bool {
    let (world, mut h) = job();
    if let Some(s) = with {
        place(&world, &mut h, s);
    }
    face(&world, &mut h, "Face1", cut);
    posting::verification_gate(&world).iter().any(|p| p.starts_with("Face1:") && p.contains("strikes a fixture"))
}

/// The holder is steel that blocks the post; a pass over the part is free of
/// it. (The stock stands on z 7.)
#[test]
fn a_pass_that_strikes_the_shank_is_stopped_at_the_post() {
    let s = ShankHolder::generic();
    assert!(!struck(18.0, Some(s)), "over the holder");
    assert!(struck(5.0, Some(s)), "through the shank, 2 mm under the part");
    assert!(!struck(5.0, None), "the holder is what it strikes");
}

/// The project file keeps the holder; it needs no newer version, because a
/// build that does not know the kind keeps the steel and says so.
#[test]
fn the_project_file_keeps_the_holder_and_its_key() {
    let (world, mut h) = job();
    let plain = project::save_text(&world).expect("text");
    place(&world, &mut h, ShankHolder { key_positions: 4, ..ShankHolder::generic() });
    h.execute(&world, shank_turn::plan(&world, HOLDER, 270).expect("turn"));
    let text = project::save_text(&world).expect("text");
    let version = |t: &str| t.lines().find(|l| l.contains("\"version\"")).map(str::to_owned);
    assert_eq!(version(&text), version(&plain), "no newer file version");
    let back = new_world();
    project::open(&back, &text).expect("loads");
    assert_eq!(holder(&back), holder(&world));
    assert_eq!(holder(&back).key_turn, 270);
    let later = text.replace("\"shank_holder\"", "\"a_later_kind\"");
    assert_ne!(later, text);
    let old = new_world();
    project::open(&old, &later).expect("loads");
    assert_eq!(format!("{:?}", steel(&old)), format!("{:?}", steel(&world)), "the steel stays");
}
