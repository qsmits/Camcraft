//! Three classes of the seat law, each found with a job that posted: steel in
//! the stock beside a fixture that carries, a confirmation for jaws that do not
//! touch, and a turned fixture that was read by the box round it.
//! Provenance: our own fixtures over plain clamping practice.

use super::*;

use camcraft_app::accessory::JawChuck;
use camcraft_app::commands::{ConfirmHang, MoveFixture, SetAccessory};

const HALF: f64 = std::f64::consts::FRAC_PI_4;

/// The stock 64 x 53.72 x 29 at Z 0 in Setup1, faced to Z 27.
fn setup1(shape: StockShape) -> (World, History) {
    let (world, mut h) = bare(None, None, shape);
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    (world, h)
}

fn add(world: &World, h: &mut History, a: &Accessory, to: Location) -> String {
    let cmd = InsertAccessory::new(world, a, Some("Setup1"), AccessoryPlacement::At(to)).expect("accessory");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

fn holds(world: &World) -> Vec<seat_check::Finding> {
    of(world, Level::Hold).into_iter().filter(|f| f.setup == "Setup1").collect()
}

fn refused(world: &World) -> bool {
    posting::post_setup_unwritten(world).is_err()
}

fn pad(length: f64, height: f64) -> Accessory {
    Accessory::Block { length, width: 40.0, height }
}

/// The bottom of the stock goes 2 mm lower, its top stays.
fn lower_the_bottom(world: &World, h: &mut History) {
    h.execute(world, SetStock::new(world, StockShape::Box { dx: 64.0, dy: 53.72, dz: 31.0 }, at(0.0, 0.0, -2.0)).expect("stock"));
    h.execute(world, GenerateOperation::new(world, "Top").expect("generate"));
}

#[test]
fn steel_in_the_stock_is_held_whatever_else_carries_the_part() {
    let (world, mut h) = setup1(RAW);
    let sunk = add(&world, &mut h, &pad(20.0, 20.0), at(-16.0, 0.0, -20.0));
    assert!(holds(&world).is_empty() && !refused(&world), "it carries the stock: {:?}", holds(&world));
    lower_the_bottom(&world, &mut h);
    assert!(refused(&world), "2 mm in the stock");
    // Another block that touches does not excuse it.
    add(&world, &mut h, &pad(20.0, 18.0), at(16.0, 0.0, -20.0));
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].fixture == sunk && found[0].what.contains("2.000 mm under its top"), "{found:?}");
    assert!(refused(&world));
    // Seated again, both carry.
    let cmd = SeatFixture::new(&world, &sunk).expect("seats");
    h.execute(&world, cmd);
    assert!(holds(&world).is_empty() && near(pose(&world, &sunk).z, -22.0), "{:?}", holds(&world));
}

#[test]
fn a_fixture_that_is_all_inside_the_stock_is_held() {
    let (world, mut h) = setup1(RAW);
    let small = add(&world, &mut h, &pad(20.0, 5.0), at(-16.0, 0.0, -5.0));
    let (world2, mut h2) = (world, h);
    h2.execute(&world2, SetStock::new(&world2, StockShape::Box { dx: 64.0, dy: 53.72, dz: 35.0 }, at(0.0, 0.0, -6.0)).expect("stock"));
    h2.execute(&world2, GenerateOperation::new(&world2, "Top").expect("generate"));
    let found = holds(&world2);
    assert!(found.iter().any(|f| f.fixture == small && f.what.contains("inside the stock of 'Setup1'")), "{found:?}");
    assert!(refused(&world2));
    // A clamp that goes into the side of the stock, beside a block that carries.
    let (world, mut h) = setup1(RAW);
    add(&world, &mut h, &pad(60.0, 20.0), at(0.0, 0.0, -20.0));
    let p = Point3::new;
    for (gap, held) in [(0.0, false), (-3.0, true)] {
        let tris = cube(p(32.0 + gap, -8.0, 5.0), p(60.0, 8.0, 20.0)).facets.to_vec();
        h.execute(&world, ImportModel::from_mesh("Stop", Mesh::from_facets(tris)));
        h.execute(&world, TagFixture::new(&world, "Stop", Some("Setup1")).expect("tag"));
        assert_eq!(holds(&world).iter().any(|f| f.fixture == "Stop"), held, "{gap}: {:?}", holds(&world));
        assert!(h.undo(&world) && h.undo(&world));
    }
}

/// A three-jaw chuck for a bar of 80, its jaws `high`, its face at `z`.
fn chucked(z: f64, high: f64) -> (World, History, String, camcraft_app::accessory::JawChuck) {
    let (world, mut h) = setup1(StockShape::Cylinder { diameter: 80.0, height: 29.0 });
    let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    let mut c = c.gripping(80.0);
    (c.jaw_height, c.step_height, c.step_depth) = (high, 0.0, 0.0);
    let name = add(&world, &mut h, &Accessory::ThreeJawChuck(c), at(0.0, 0.0, z));
    (world, h, name, c)
}

#[test]
fn a_chuck_that_does_not_reach_the_part_has_no_confirmation() {
    // The face 40 under the bar, jaws 30 high: they end 10 mm under it.
    let (world, _, name, _) = chucked(-40.0, 30.0);
    assert!(holds(&world).len() == 1 && holds(&world)[0].hang.is_none(), "{:?}", holds(&world));
    assert!(ConfirmHang::new(&world, &name).is_err() && refused(&world), "no jaw touches the bar");

    // The face 10 under it: the jaws hold 20 mm of the bar.
    let (world, mut h, name, c) = chucked(-10.0, 30.0);
    let cmd = ConfirmHang::new(&world, &name).expect("the jaws hold it");
    h.execute(&world, cmd);
    assert!(holds(&world).is_empty() && !refused(&world), "{:?}", holds(&world));
    // Each size that decides it ends the word.
    for (what, c) in [
        ("jaws 5 high, that end under the bar", camcraft_app::accessory::JawChuck { jaw_height: 5.0, ..c }),
        ("other jaws, that still reach it", camcraft_app::accessory::JawChuck { jaw_height: 25.0, ..c }),
        ("narrower jaws", camcraft_app::accessory::JawChuck { jaw_width: c.jaw_width * 0.8, ..c }),
    ] {
        let cmd = SetAccessory::new(&world, &name, Accessory::ThreeJawChuck(c)).expect(what);
        h.execute(&world, cmd);
        assert!(holds(&world).len() == 1 && refused(&world), "{what}: {:?}", holds(&world));
        assert!(h.undo(&world) && holds(&world).is_empty(), "{what}: and back");
    }
}

#[test]
fn a_mod_vise_under_the_part_has_no_confirmation() {
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    let inch = 25.4;
    let params = plate::preset("12 x 12 in").expect("preset").params();
    // As in `placed`, for the raw block: the fixed face touches Y -26.86.
    let corner = |z: f64| at(-3.5 * inch, -26.86 - fixed.face_offset - 2.5 * inch, z);
    let (world, mut h) = setup1(RAW);
    let cmd = InsertPlate::new(&world, &params, Some("Setup1"), PlatePlacement::At(corner(0.0))).expect("plate");
    let plate = cmd.name().to_owned();
    h.execute(&world, cmd);
    let cmd = PlaceModVisePair::new(&world, &plate, &fixed, &adj, "C3", 0.0).expect("fits");
    h.execute(&world, cmd);
    assert!(holds(&world).is_empty(), "{:?}", holds(&world));
    // The stock goes up: over the blocks no word helps, between them one does.
    let tall = fixed.jaw_height.min(adj.jaw_height);
    for (up, word) in [(tall + 10.0, false), (0.5 * tall, true)] {
        h.execute(&world, SetStock::new(&world, RAW, at(0.0, 0.0, up)).expect("stock"));
        let found = holds(&world);
        assert!(found.len() == 1 && found[0].hang.is_some() == word, "{up} over a pair {tall} high: {found:?}");
        assert_eq!(ConfirmHang::new(&world, &plate).is_ok(), word, "{up}");
        assert!(h.undo(&world));
    }
}

#[test]
fn soft_jaws_under_the_part_have_no_confirmation() {
    for (low, word) in [(25.0, false), (5.0, true)] {
        let (world, _, vise, _) = soft_vise(26.86, -low, 20.0, None);
        let found = of(&world, Level::Hold);
        assert!(found.len() == 1 && found[0].fixture == vise && found[0].hang.is_some() == word, "{low}: {found:?}");
    }
}

/// A square subplate of 100 whose corner box is far wider than itself.
fn turned_plate(world: &World, h: &mut History, x: f64) -> String {
    let plate = Accessory::RotarySubplate { length: 100.0, width: 100.0, thickness: 10.0, bore_spacing: 50.0, bore_x: 25.0, bore_y: 50.0, bore_diameter: 10.0 };
    let to = Location { pos: Point3::new(x, x, -10.0), rot: quat_from_axis_angle(2, HALF) };
    add(world, h, &plate, to)
}

#[test]
fn a_turned_plate_carries_only_what_is_over_it() {
    // Its box reaches under the part, the plate itself ends 14 mm before it.
    let (world, mut h) = setup1(RAW);
    let low = add(&world, &mut h, &pad(20.0, 18.0), at(0.0, 0.0, -20.0));
    let alone = holds(&world);
    assert!(alone.len() == 1 && alone[0].fixture == low, "2 mm of air: {alone:?}");
    turned_plate(&world, &mut h, -92.677_67);
    assert_eq!(holds(&world).len(), 1, "the plate beside the part excuses nothing: {:?}", holds(&world));
    assert!(refused(&world));
    assert!(h.undo(&world));
    // Under the middle of the part it does carry it.
    turned_plate(&world, &mut h, -20.0);
    assert!(holds(&world).is_empty(), "{:?}", holds(&world));
}

#[test]
fn a_turned_plate_beside_the_part_makes_no_holder_a_spare_one() {
    let (world, mut h) = setup1(RAW);
    let holder = Accessory::ShankHolder(camcraft_app::accessory::ShankHolder::generic());
    let name = add(&world, &mut h, &holder, at(150.0, 150.0, 0.0));
    assert!(holds(&world).iter().any(|f| f.fixture == name), "nothing has the part: {:?}", seat_check::findings(&world));
    turned_plate(&world, &mut h, -92.677_67);
    assert!(holds(&world).iter().any(|f| f.fixture == name) && refused(&world), "{:?}", seat_check::findings(&world));
}

/// An operation that was made before the first setup names no setup. Its file
/// says the same warning as the whole program.
#[test]
fn an_operation_without_a_setup_keeps_its_warning_in_its_own_file() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -24.0, 0.0), Point3::new(30.0, 24.0, 27.0))));
    h.execute(&world, SetStock::new(&world, RAW, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    h.execute(&world, CreateSetup::new(&world, Some("Side A"), None).expect("setup"));
    let e = model::find_by_name(&world, "Top").expect("op");
    assert_eq!(model::operation_of(&world, &e).expect("op").setup, None, "it names no setup");
    h.execute(&world, ImportModel::from_mesh("My vise", cube(Point3::new(-40.0, -60.0, -60.0), Point3::new(40.0, 60.0, 0.0))));
    h.execute(&world, TagFixture::new(&world, "My vise", Some("Side A")).expect("tag"));
    let said = seat_check::findings(&world);
    assert!(said.len() == 1 && said[0].level == Level::Unchecked, "{said:?}");
    let dir = std::env::temp_dir().join(format!("law-8305-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let files = posting::post_per_op(&world, &dir, "law").expect("posts");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(files.len() == 1 && files[0].posted.warnings.iter().any(|w| w.contains("My vise")), "{:?}", files[0].posted.warnings);
}

/// A nest that is cut right through carries nothing, also when the jaw stands
/// at the height of the underside.
#[test]
fn a_nest_cut_right_through_at_the_height_of_the_part_carries_nothing() {
    let (world, mut h, low) = plated(-2.0, 150.0);
    put(&world, &mut h, &soft(20.0, Some(nest(10.0, 20.0))), at(0.0, 10.0, 0.0));
    let found = of(&world, Level::Hold);
    assert!(found.iter().any(|f| f.fixture == low && near(f.up, 2.0)), "{:?}", seat_check::findings(&world));
}

/// `shape` that nothing cut yet, turned over in Setup2 with a cut there, and the
/// height of its underside.
pub(super) fn turned_over(shape: StockShape) -> (World, History, f64) {
    let (world, mut h) = bare(None, Some(AlignPreset::FlipX), shape);
    activate(&world, &mut h, "Setup2");
    op(&world, &mut h, "Back", SrcRef::Stock, face(27.0));
    let low = held_stock::held(&world, Some("Setup2")).expect("known").expect("carried").whole().expect("box").min.z;
    (world, h, low)
}

/// Steel in the stock holds the post beside a block that carries: under the part,
/// and all inside it, where the #321 check does not read an uncut stock.
#[test]
fn steel_in_an_uncut_stock_that_is_taken_over_is_held() {
    let small = Accessory::Block { length: 20.0, width: 40.0, height: 20.0 };
    for (z, held) in [(0.0, false), (2.0, true), (25.0, true)] {
        let (world, mut h, low) = turned_over(RAW);
        put(&world, &mut h, &small, at(16.0, 0.0, low - 20.0));
        put(&world, &mut h, &small, at(-16.0, 0.0, low - 20.0 + z));
        assert_eq!(refused(&world), held, "{z} up: {:?}", posting::verification_gate(&world));
    }
}

/// The same once an operation of the first setup cut the stock.
#[test]
fn steel_all_inside_a_cut_stock_is_held_too() {
    for (z, held) in [(-20.0, false), (3.0, true)] {
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        op(&world, &mut h, "Back", SrcRef::Stock, face(27.0));
        put(&world, &mut h, &Accessory::Block { length: 20.0, width: 40.0, height: 20.0 }, at(16.0, 0.0, -20.0));
        put(&world, &mut h, &Accessory::Block { length: 20.0, width: 40.0, height: 20.0 }, at(-16.0, 0.0, z));
        assert_eq!(refused(&world), held, "{z}: {:?}", posting::verification_gate(&world));
    }
}

/// An imported fixture alone, inside a stock that nothing cut yet.
#[test]
fn an_imported_fixture_alone_inside_an_uncut_stock_is_held() {
    let p = Point3::new;
    for (inside, held) in [(0.0, false), (3.0, true)] {
        let (world, mut h, low) = turned_over(RAW);
        import(&world, &mut h, "Stop", &[(p(32.0 - inside, -8.0, low + 5.0), p(60.0, 8.0, low + 20.0))]);
        let found = of(&world, Level::Hold);
        assert_eq!(found.iter().any(|f| f.fixture == "Stop"), held, "{inside}: {:?}", seat_check::findings(&world));
        assert_eq!(posting::post_setup_unwritten(&world).is_err(), held, "{inside}: {:?}", posting::verification_gate(&world));
    }
}

/// A three-jaw chuck for a bar of 80, its jaws `high`, its face `under` the bar.
fn carried_chucked(under: f64, high: f64) -> (World, History, String, JawChuck) {
    let (world, mut h, low) = turned_over(StockShape::Cylinder { diameter: 80.0, height: 29.0 });
    let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    let mut c = c.gripping(80.0);
    (c.jaw_height, c.step_height, c.step_depth) = (high, 0.0, 0.0);
    let name = put(&world, &mut h, &Accessory::ThreeJawChuck(c), at(0.0, 0.0, low - under));
    (world, h, name, c)
}

#[test]
fn a_chuck_on_carried_stock_that_does_not_reach_the_part_has_no_confirmation() {
    // The face 40 under the bar, jaws 30 high: they end 10 mm under it.
    let (world, _, name, _) = carried_chucked(40.0, 30.0);
    let found = of(&world, Level::Hold);
    assert!(found.len() == 1 && found[0].hang.is_none(), "{found:?}");
    assert!(ConfirmHang::new(&world, &name).is_err() && refused(&world), "no jaw touches the bar");

    // The face 10 under it: the jaws hold 20 mm of the bar.
    let (world, mut h, name, c) = carried_chucked(10.0, 30.0);
    let cmd = ConfirmHang::new(&world, &name).expect("the jaws hold it");
    h.execute(&world, cmd);
    assert!(of(&world, Level::Hold).is_empty(), "{:?}", seat_check::findings(&world));
    // Each size of the chuck ends the word.
    for (what, c) in [
        ("jaws 5 high, that end under the bar", JawChuck { jaw_height: 5.0, ..c }),
        ("other jaws, that still reach it", JawChuck { jaw_height: 25.0, ..c }),
        ("narrower jaws", JawChuck { jaw_width: c.jaw_width * 0.8, ..c }),
    ] {
        let cmd = SetAccessory::new(&world, &name, Accessory::ThreeJawChuck(c)).expect(what);
        h.execute(&world, cmd);
        assert!(of(&world, Level::Hold).len() == 1 && refused(&world), "{what}: {:?}", seat_check::findings(&world));
        assert!(h.undo(&world) && of(&world, Level::Hold).is_empty(), "{what}: and back");
    }
}

#[test]
fn a_mod_vise_under_the_carried_part_has_no_confirmation() {
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    let inch = 25.4;
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let (world, mut h, low) = turned_over(RAW);
    let corner = |z: f64| at(-3.5 * inch, -26.86 - fixed.face_offset - 2.5 * inch, z);
    let cmd = InsertPlate::new(&world, &params, Some("Setup2"), PlatePlacement::At(corner(low))).expect("plate");
    let plate = cmd.name().to_owned();
    h.execute(&world, cmd);
    let cmd = PlaceModVisePair::new(&world, &plate, &fixed, &adj, "C3", 0.0).expect("fits");
    h.execute(&world, cmd);
    assert!(of(&world, Level::Hold).is_empty(), "{:?}", seat_check::findings(&world));
    // The plate goes down with its blocks: under the part no word helps, round
    // it one does.
    let tall = fixed.jaw_height.min(adj.jaw_height);
    for (down, word) in [(tall + 10.0, false), (0.5 * tall, true)] {
        h.execute(&world, MoveFixture::new(&world, &plate, corner(low - down)).expect("down"));
        let found = of(&world, Level::Hold);
        assert!(found.len() == 1 && found[0].hang.is_some() == word, "{down} under a pair {tall} high: {found:?}");
        assert_eq!(ConfirmHang::new(&world, &plate).is_ok(), word, "{down}");
        assert!(h.undo(&world));
    }
}
