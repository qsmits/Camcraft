//! Workholding slice 42k in a setup that takes over the machined stock
//! (#8305): the shank stands at the face that lies on it, a gap or steel there
//! holds the post, and one command seats it again.

use super::*;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::commands::{ActivateSetup, ConfirmHang, EditOperationParams, InsertPlate, InsertVise, PlatePlacement, SeatFixture, VisePlacement};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{OpType, retype_params};
use camcraft_app::seat_check::{self, Finding, Level};
use camcraft_app::setup_align::{self, AlignPreset};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::setup_turn::held_centre;
use camcraft_app::held_stock;

/// The contour of the part down its sides, through to its underside.
fn sides(world: &World, h: &mut History) {
    let params = OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(50.0),
        retract_z: Height::fixed(40.0),
        top_z: Height::fixed(27.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 4.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    };
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(world, AddTool::new(world, "EM-1000-4FL", tool).expect("tool"));
    h.execute(world, CreateOperation::new(world, "Sides", "EM-1000-4FL", SrcRef::Entity("part".into()), params).expect("op"));
    h.execute(world, GenerateOperation::new(world, "Sides").expect("generate"));
}

/// A 60 x 48 x 27 part off the middle of a 64 x 53.72 x 29 block, faced and
/// milled through on its sides in Setup1, turned over in Setup2.
fn turned_over() -> (World, History) {
    turned_over_with(cube(Point3::new(-30.0, -26.0, 0.0), Point3::new(30.0, 22.0, 27.0)))
}

fn turned_over_with(part: Mesh) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 64.0, dy: 53.72, dz: 29.0 }, Location::default()).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    face(&world, &mut h, "Top", 27.0);
    sides(&world, &mut h);
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
    (world, h)
}

/// In a setup that takes what the first leaves, the shank stands under the
/// middle of the machined part: 48 wide where the sides are milled through
/// (their films of no height carry nothing), 2 mm higher than the raw block.
#[test]
fn in_a_carried_setup_the_shank_stands_under_the_machined_stock() {
    let (world, mut h) = turned_over();
    let held = held_stock::box_to_hold(&world, Some("Setup2"), "the shank holder under").expect("machined stock");
    assert!((held.max.y - held.min.y - 48.0).abs() < 0.02, "48 wide, not 53.72: {held:?}");
    let raw = model::stock_world_aabb_for(&world, Some("Setup2")).expect("its own block");
    place_in(&world, &mut h, "Setup2");
    let at = pose(&world).pos;
    let part = held_centre(&world, setup_align::alignment(&world, Some("Setup2")).expect("turned")).expect("a part");
    assert!((at.x - part.x).abs() < 0.02 && (at.y - part.y).abs() < 0.02, "under the middle of the part: {at:?} {part:?}");
    assert!((at.y - 0.5 * (raw.min.y + raw.max.y)).abs() > 1.0, "not of the raw block: {at:?} {raw:?}");
    assert!((at.z - held.min.z).abs() < 1e-9 && at.z - raw.min.z > 1.9, "at the faced side: {at:?} {raw:?}");
    h.execute(&world, shank_turn::plan(&world, HOLDER, 90).expect("turn"));
    assert!(shank_turn::seated(&world, Some("Setup2"), &holder(&world), &pose(&world)), "still under it after a turn of the key");
}

fn place_in(world: &World, h: &mut History, setup: &str) {
    let cmd = InsertAccessory::new(world, &Accessory::ShankHolder(ShankHolder::generic()), Some(setup), AccessoryPlacement::OnStock);
    h.execute(world, cmd.expect("fits"));
}

/// A stock that is not known gives no seat (the block of Setup1 changed after
/// its cuts): refused by name, never the raw block in its place.
#[test]
fn a_stock_that_is_not_known_refuses_the_seat() {
    let (world, mut h) = turned_over();
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 64.0, dy: 53.72, dz: 31.0 }, Location::default()).expect("stock"));
    let cmd = InsertAccessory::new(&world, &Accessory::ShankHolder(ShankHolder::generic()), Some("Setup2"), AccessoryPlacement::OnStock);
    let why = cmd.err().map(|e| e.to_string()).unwrap_or_default();
    assert_eq!(why, "Generate Top first: Setup2 stands on the stock that Setup1 leaves.");
}

fn place_at(world: &World, h: &mut History, at: Point3) {
    let at = AccessoryPlacement::At(Location { pos: at, rot: IDENTITY_Q });
    let cmd = InsertAccessory::new(world, &Accessory::ShankHolder(ShankHolder::generic()), Some("Setup2"), at);
    h.execute(world, cmd.expect("by position"));
}

/// What the seat check says of the one holder.
fn found(world: &World) -> Option<Finding> {
    let mut all = seat_check::findings(world);
    assert!(all.len() <= 1, "{all:?}");
    all.pop()
}

/// The geometry as it stands decides, whatever put the holder there: a gap
/// over the shank's end and steel past the face hold, by a hair too, and one
/// command seats it. The part is bolted, so no word lets it hang.
#[test]
fn a_gap_or_steel_at_the_shanks_end_holds_until_it_is_seated_again() {
    let (world, mut h) = turned_over();
    place_in(&world, &mut h, "Setup2");
    assert_eq!(found(&world), None, "it stands at the stock");
    let at = pose(&world).pos;
    for off in [-2.0, -0.1, 0.1, 3.0] {
        let to = Location { pos: Point3::new(at.x, at.y, at.z + off), rot: IDENTITY_Q };
        h.execute(&world, MoveFixture::locating(&world, HOLDER, to).expect("move"));
        let f = found(&world).unwrap_or_else(|| panic!("{off} mm off is found"));
        assert_eq!((f.fixture.as_str(), f.level), (HOLDER, Level::Hold), "{off}: {}", f.text());
        assert!((f.up + off).abs() < 1e-6 && f.text().contains("the end of its shank"), "{off}: {}", f.text());
        assert!(f.hang.is_none() && ConfirmHang::new(&world, HOLDER).is_err(), "{off}: the part cannot hang over a shank");
        h.execute(&world, SeatFixture::new(&world, HOLDER).expect("seat"));
        assert_eq!(found(&world), None, "{off}: seated");
        assert!(h.undo(&world) && h.undo(&world), "one undo step each");
    }
    // Off the middle and at the face: bolted there on purpose.
    let beside = Location { pos: Point3::new(at.x + 8.0, at.y, at.z), rot: IDENTITY_Q };
    h.execute(&world, MoveFixture::locating(&world, HOLDER, beside).expect("move"));
    assert_eq!(found(&world), None, "the face lies on the shank there too");
    let half = std::f64::consts::FRAC_1_SQRT_2;
    h.execute(&world, MoveFixture::locating(&world, HOLDER, Location { pos: at, rot: [half, 0.0, 0.0, half] }).expect("tilt"));
    let f = found(&world).expect("a tilted holder is named");
    assert!(f.level == Level::Hold && f.text().contains("tilted"), "{}", f.text());
}

/// A deeper cut in the setup before it opens a gap under a right fit.
#[test]
fn a_deeper_cut_ahead_is_found_after_a_right_fit() {
    let (world, mut h) = turned_over();
    place_in(&world, &mut h, "Setup2");
    let Some(e) = model::find_by_name(&world, "Top") else { panic!("the op") };
    let mut p = model::operation_of(&world, &e).expect("op").params;
    if let OpParams::Face { cut_z, .. } = &mut p {
        *cut_z = Height::fixed(26.0);
    }
    h.execute(&world, EditOperationParams::new(&world, "Top", p).expect("edit"));
    assert!(found(&world).is_some_and(|f| f.level == Level::Note), "not known before it is generated");
    for op in ["Top", "Sides"] {
        h.execute(&world, GenerateOperation::new(&world, op).expect(op));
    }
    let f = found(&world).expect("found");
    assert!(f.level == Level::Hold && (f.up - 1.0).abs() < 0.02, "{}", f.text());
}

/// Beside the part no face lies on the shank: held as the only fixture, with
/// the way to the middle.
#[test]
fn a_holder_beside_the_part_holds_and_goes_under_its_middle() {
    let (world, mut h) = turned_over();
    let raw = model::stock_world_aabb_for(&world, Some("Setup2")).expect("its own block");
    place_at(&world, &mut h, Point3::new(100.0, 0.0, raw.min.z));
    let f = found(&world).expect("found");
    assert!(f.level == Level::Hold && f.text().contains("no stock stands over the end of its shank"), "{}", f.text());
    h.execute(&world, SeatFixture::new(&world, HOLDER).expect("seat"));
    assert!(shank_turn::seated(&world, Some("Setup2"), &holder(&world), &pose(&world)));
    assert_eq!(found(&world), None);
}

/// The part of [`turned_over`] with a 40 x 32 pocket in its top, 5 deep.
fn recessed() -> Mesh {
    let ring = |x: f64, y0: f64, y1: f64, z: f64| [(-x, y0), (x, y0), (x, y1), (-x, y1)].map(|(x, y)| Point3::new(x, y, z));
    let (low, high) = (ring(30.0, -26.0, 22.0, 0.0), ring(30.0, -26.0, 22.0, 27.0));
    let (rim, floor) = (ring(20.0, -18.0, 14.0, 27.0), ring(20.0, -18.0, 14.0, 22.0));
    let mut t = Vec::new();
    let mut quad = |a, b, c, d| t.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    quad(low[3], low[2], low[1], low[0]);
    quad(floor[0], floor[1], floor[2], floor[3]);
    for i in 0..4 {
        let j = (i + 1) % 4;
        quad(low[i], low[j], high[j], high[i]);
        quad(high[i], high[j], rim[j], rim[i]);
        quad(rim[i], rim[j], floor[j], floor[i]);
    }
    Mesh::from_facets(t)
}

/// A pocket in the faced side is over the shank once the part is turned: the
/// shank stands at the floor that lies on it, not at the rim beside it.
#[test]
fn over_a_pocket_the_shank_stands_at_its_floor() {
    let (world, mut h) = turned_over_with(recessed());
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let mut p = retype_params(&face_params(22.0), OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepover, stepdown, .. } = &mut p {
        (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(50.0), None, Height::fixed(27.0), Height::fixed(22.0));
        (*stepover, *stepdown) = (4.0, 5.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Hollow", "EM-1000-4FL", SrcRef::Entity("part".into()), p).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Hollow").expect("generate"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    place_in(&world, &mut h, "Setup2");
    let rim = held_stock::box_to_hold(&world, Some("Setup2"), "the shank holder under").expect("known").min.z;
    let at = pose(&world).pos;
    assert!((at.z - rim - 5.0).abs() < 0.02, "at the floor of the pocket, 5 over the rim: {at:?} {rim}");
    assert_eq!(found(&world), None, "and nothing to say");
    // At the rim the part would come down on it: a gap of the pocket's depth.
    let low = Location { pos: Point3::new(at.x, at.y, rim), rot: IDENTITY_Q };
    h.execute(&world, MoveFixture::locating(&world, HOLDER, low).expect("move"));
    let f = found(&world).expect("found");
    assert!(f.level == Level::Hold && (f.up - 5.0).abs() < 0.02, "{}", f.text());
}

/// The part is bolted to the shank: the holder is what carries it, with no
/// vise. A vise beside it is a spare one; a plate far under the holder does
/// not take its place; and a holder beside the part is the spare one when
/// blocks carry it.
#[test]
fn the_holder_carries_the_part_by_the_end_of_its_shank_with_no_vise() {
    let (world, mut h) = turned_over();
    place_in(&world, &mut h, "Setup2");
    let add = |h: &mut History, kind: &str, at: Point3| {
        let a = Accessory::default_of(kind).expect(kind);
        let cmd = InsertAccessory::new(&world, &a, Some("Setup2"), AccessoryPlacement::At(Location { pos: at, rot: IDENTITY_Q })).expect(kind);
        let name = cmd.name().to_owned();
        h.execute(&world, cmd);
        name
    };
    let holds = || seat_check::findings(&world).into_iter().filter(|f| f.level == Level::Hold).collect::<Vec<_>>();
    assert_eq!(found(&world), None, "no vise is needed");

    let vise = camcraft_app::vise::size("125 mm").expect("125").half_open();
    let beside = VisePlacement::At(Location { pos: Point3::new(400.0, 0.0, 0.0), rot: IDENTITY_Q });
    h.execute(&world, InsertVise::new(&world, &vise, Some("Setup2"), beside).expect("vise"));
    assert_eq!(holds(), Vec::new(), "a spare vise beside a bolted part");
    assert!(h.undo(&world));

    // The holder 3 mm low, with a block under the part that does not touch it
    // either: the shank's end is judged, and it holds.
    let at = pose(&world).pos;
    let low = Location { pos: Point3::new(at.x, at.y, at.z - 3.0), rot: IDENTITY_Q };
    h.execute(&world, MoveFixture::locating(&world, HOLDER, low).expect("low"));
    let block = add(&mut h, "block", Point3::new(at.x + 20.0, at.y, at.z - 40.0));
    let f = holds();
    let mut names: Vec<&str> = f.iter().map(|f| f.fixture.as_str()).collect();
    names.sort_unstable();
    let mut both = [HOLDER, block.as_str()];
    both.sort_unstable();
    assert_eq!(names, both, "neither touches, so neither excuses the other: {f:?}");

    // The holder goes aside and the block touches: the block carries.
    h.execute(&world, MoveFixture::locating(&world, HOLDER, Location { pos: Point3::new(300.0, 0.0, at.z), rot: IDENTITY_Q }).expect("aside"));
    let up = Location { pos: Point3::new(at.x, at.y, at.z - 25.4), rot: IDENTITY_Q };
    h.execute(&world, MoveFixture::locating(&world, &block, up).expect("block up"));
    assert_eq!(holds(), Vec::new(), "the block carries, the holder is a spare one");
    assert!(seat_check::findings(&world).iter().any(|f| f.fixture == HOLDER && f.level == Level::Note), "and that is said");
}

/// A plate under the part from 20 mm beside the shank, its top at `z`.
fn plate_beside(world: &World, h: &mut History, z: f64) -> String {
    let at = pose(world).pos;
    let params = camcraft_app::plate::preset("12 x 12 in").expect("preset").params();
    let to = Location { pos: Point3::new(at.x + 20.0, at.y - 150.0, z), rot: IDENTITY_Q };
    let cmd = InsertPlate::new(world, &params, Some("Setup2"), PlatePlacement::At(to)).expect("plate");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

/// The end of the shank is the proof, and nothing else of the holder: one that
/// touches leaves a low plate a warning with its gap, one with a gap or beside
/// the part leaves the plate held, and a right plate does not excuse the gap.
#[test]
fn only_a_shank_that_touches_is_proof_for_a_low_plate() {
    let (world, mut h) = turned_over();
    place_in(&world, &mut h, "Setup2");
    let at = pose(&world).pos;
    let of = |level: Level| seat_check::findings(&world).into_iter().filter(|f| f.level == level).collect::<Vec<_>>();
    let plate = plate_beside(&world, &mut h, at.z - 2.0);
    assert_eq!(of(Level::Hold), Vec::new(), "the shank carries the part");
    let said = of(Level::Unchecked);
    assert!(said.iter().any(|f| f.what.contains(&plate) && f.what.contains("by 2.000 mm")), "the low plate and its gap: {said:?}");
    // The holder with a gap, then beside the part: the plate is held.
    for to in [Point3::new(at.x, at.y, at.z - 3.0), Point3::new(at.x - 300.0, at.y, at.z)] {
        h.execute(&world, MoveFixture::locating(&world, HOLDER, Location { pos: to, rot: IDENTITY_Q }).expect("move"));
        let held = of(Level::Hold);
        assert!(held.iter().any(|f| f.fixture == plate && (f.up - 2.0).abs() < 1e-6), "{to:?}: {held:?}");
        assert!(h.undo(&world));
    }
    assert!(h.undo(&world), "the plate goes");
    // A right plate, and the holder with a gap: only the holder holds.
    plate_beside(&world, &mut h, at.z);
    assert_eq!(seat_check::findings(&world), Vec::new(), "both touch");
    h.execute(&world, MoveFixture::locating(&world, HOLDER, Location { pos: Point3::new(at.x, at.y, at.z - 3.0), rot: IDENTITY_Q }).expect("low"));
    let held = of(Level::Hold);
    assert!(held.len() == 1 && held[0].fixture == HOLDER, "{held:?}");
}

/// The machined part ends at X 30: the exact stock is read at its edge.
#[test]
fn an_axis_beside_the_machined_part_holds_and_half_an_end_is_said() {
    let (world, mut h) = turned_over();
    place_in(&world, &mut h, "Setup2");
    let at = pose(&world).pos;
    for (x, level, words) in [(19.8, None, ""), (29.7, Some(Level::Unchecked), "only half"), (35.0, Some(Level::Hold), "stands beside")] {
        let to = Location { pos: Point3::new(at.x + x, at.y, at.z), rot: IDENTITY_Q };
        h.execute(&world, MoveFixture::locating(&world, HOLDER, to).expect("move"));
        let f = found(&world);
        assert_eq!(f.as_ref().map(|f| f.level), level, "{x}: {f:?}");
        assert!(f.is_none_or(|f| f.text().contains(words)), "{x}");
    }
}
