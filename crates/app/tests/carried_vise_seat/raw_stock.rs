//! The seat law of #8305 in the first setup: workholding that was seated
//! right does not fit when the raw stock changes under it. The numbers are
//! those of a walk by click (parallels, sides) and of a probe (floor, jaws).
//! Provenance: our own fixtures over plain vise practice.

use super::*;

const SEAT: f64 = 16.0;

/// Setup1 with the block 64 x 53.72 x 29 at Z 0, faced, and nothing else.
fn setup1(shape: StockShape) -> (World, History) {
    let (world, mut h) = bare(None, None, shape);
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    (world, h)
}

fn restock(world: &World, h: &mut History, shape: StockShape, z: f64) {
    h.execute(world, SetStock::new(world, shape, at(0.0, 0.0, z)).expect("stock"));
}

fn boxed(dy: f64) -> StockShape {
    StockShape::Box { dx: 64.0, dy, dz: 29.0 }
}

fn vise(world: &World, h: &mut History, p: &ViseParams, y: f64, z: f64) -> String {
    let cmd = InsertVise::new(world, p, Some("Setup1"), VisePlacement::At(at(0.0, y, z))).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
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

/// The block in a vise, on parallels or on the floor, seated right.
fn seated(on_parallels: bool) -> (World, History, String) {
    let (world, mut h) = setup1(boxed(53.72));
    let floor = if on_parallels { -SEAT } else { 0.0 };
    let p = low_vise(if on_parallels { SEAT + 12.0 } else { 12.0 }).with_opening(53.72);
    let name = vise(&world, &mut h, &p, 26.86, floor);
    if on_parallels {
        let bars = Accessory::Parallels { height: SEAT, thickness: 3.0, length: 100.0, spacing: 47.72 };
        add(&world, &mut h, &bars, at(0.0, 0.0, floor));
    }
    assert!(holds(&world).is_empty(), "seated: {:?}", seat_check::findings(&world));
    activate(&world, &mut h, "Setup1");
    assert!(posting::post_setup_unwritten(&world).is_ok(), "a right vise posts");
    (world, h, name)
}

#[test]
fn a_vise_that_fitted_once_is_held_when_the_raw_stock_changes() {
    // (on parallels, the new width, the new underside, the words)
    let cases = [
        (true, 53.72, 2.0, "starts 2.000 mm over the parallels on its floor"),
        (true, 61.72, 0.0, "a jaw stands 4.000 mm in the stock"),
        (true, 49.72, 0.0, "a jaw stands 2.000 mm off the stock"),
        (false, 53.72, 2.0, "starts 2.000 mm over its floor"),
        (false, 53.72, -2.0, "reaches 2.000 mm under the top of its floor"),
        (false, 57.72, 0.0, "a jaw stands 2.000 mm in the stock"),
        (false, 53.72, -12.36, "reaches 12.360 mm under the top of its floor"),
    ];
    for (bars, wide, z, words) in cases {
        let (world, mut h, name) = seated(bars);
        restock(&world, &mut h, boxed(wide), z);
        let found = holds(&world);
        assert!(found.len() == 1 && found[0].fixture == name && found[0].what.contains(words), "{words}: {found:?}");
        assert!(found[0].what.contains("the stock of 'Setup1'") || !words.contains("floor"), "{found:?}");
        let _ = GenerateOperation::new(&world, "Top").map(|c| h.execute(&world, c));
        let why = posting::post_setup_unwritten(&world).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(why.contains(&name), "{words}: the post is held: {why}");
        // One click and one undo step.
        let before = pose(&world, &name);
        let cmd = SeatFixture::new(&world, &name).expect("seats");
        h.execute(&world, cmd);
        assert!(holds(&world).is_empty(), "{words}: {:?}", holds(&world));
        assert!(h.undo(&world));
        assert!(near(pose(&world, &name).z, before.z) && holds(&world).len() == 1, "{words}: one undo step");
    }
}

#[test]
fn the_word_that_the_part_hangs_stands_for_a_raw_stock_too() {
    let (world, mut h, name) = seated(false);
    restock(&world, &mut h, boxed(53.72), 2.0);
    let cmd = camcraft_app::commands::ConfirmHang::new(&world, &name).expect("a gap only");
    h.execute(&world, cmd);
    assert!(holds(&world).is_empty(), "{:?}", holds(&world));
    restock(&world, &mut h, boxed(53.72), 3.0);
    assert_eq!(holds(&world).len(), 1, "another gap asks again");
}

#[test]
fn a_plate_and_a_block_are_held_with_a_gap_or_steel_in_the_raw_stock() {
    for (z, words) in [(0.0, ""), (2.0, "starts 2.000 mm over its top"), (-2.0, "reaches 2.000 mm under its top")] {
        for plated in [true, false] {
            let (world, mut h) = setup1(boxed(53.72));
            if plated {
                let params = plate::preset("12 x 12 in").expect("preset").params();
                let cmd = InsertPlate::new(&world, &params, Some("Setup1"), PlatePlacement::At(at(-150.0, -150.0, 0.0))).expect("plate");
                h.execute(&world, cmd);
            } else {
                add(&world, &mut h, &Accessory::Block { length: 60.0, width: 40.0, height: 20.0 }, at(0.0, 0.0, -20.0));
            }
            restock(&world, &mut h, boxed(53.72), z);
            let found = holds(&world);
            assert!(if words.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].what.contains(words) }, "{plated} {z}: {found:?}");
        }
    }
}

#[test]
fn a_round_bar_in_the_vise_is_judged_as_a_bar() {
    let bar = |diameter: f64| StockShape::Cylinder { diameter, height: 29.0 };
    let (world, mut h) = setup1(bar(80.0));
    let name = vise(&world, &mut h, &low_vise(12.0).with_opening(80.0), 40.0, 0.0);
    assert!(holds(&world).is_empty(), "{:?}", holds(&world));
    restock(&world, &mut h, bar(76.0), 0.0);
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].fixture == name && found[0].what.contains("2.000 mm off the stock"), "{found:?}");
    // The fit stands at the bar.
    let (world, mut h) = setup1(bar(80.0));
    let cmd = InsertVise::new(&world, &low_vise(12.0), Some("Setup1"), VisePlacement::FitStock).expect("fits");
    h.execute(&world, cmd);
    assert!(holds(&world).is_empty(), "{:?}", holds(&world));
}

#[test]
fn a_chuck_on_a_rotary_axis_is_said_and_not_held() {
    let (world, mut h) = setup1(boxed(53.72));
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let chuck = Accessory::default_of("three_jaw_chuck").expect("chuck");
    add(&world, &mut h, &chuck, Location { pos: Point3::new(-100.0, 0.0, 14.0), rot: [0.0, half, 0.0, half] });
    assert!(holds(&world).is_empty(), "{:?}", holds(&world));
    assert!(of(&world, Level::Unchecked).iter().any(|f| f.what.contains("tilted")), "{:?}", seat_check::findings(&world));
}

/// The part turned over and turned a quarter in the vise of Setup2, on the stock
/// that Setup1 faced: 64 x 53.72 becomes 53.72 x 64, so the vise that was closed on
/// 53.72 opens to 64. Its height does not change, and one undo takes all back.
#[test]
fn a_quarter_turn_in_the_second_setup_closes_the_vise_on_the_machined_stock() {
    use camcraft_app::commands::vise_refit::TurnInVise;
    let (world, mut h) = bare(None, Some(AlignPreset::FlipX), boxed(53.72));
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    activate(&world, &mut h, "Setup2");
    let cmd = InsertVise::new(&world, &low_vise(12.0), Some("Setup2"), VisePlacement::FitStock).expect("fits");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let (before, wide) = (pose(&world, &name), opening(&world, &name));
    assert!(near(wide, 53.72), "{wide}");
    let low = held_stock::held(&world, Some("Setup2")).expect("known").expect("taken over").whole().expect("box").min.z;
    assert!(near(before.z, low), "on the faced side: {} {low}", before.z);
    h.execute(&world, TurnInVise::new(&world, "Setup2", [0.0, 0.0, 90.0], TurnPivot::PartCentre).expect("turns"));
    assert!(near(opening(&world, &name), 64.0), "{}", opening(&world, &name));
    assert!(near(pose(&world, &name).z, before.z), "the same height");
    assert!(of(&world, Level::Hold).is_empty(), "{:?}", seat_check::findings(&world));
    assert!(h.undo(&world));
    assert!(near(opening(&world, &name), 53.72) && near(pose(&world, &name).y, before.y));
}

/// A lathe setup is not judged, and imported fixtures alone say nothing.
#[test]
fn a_lathe_and_an_imported_fixture_are_left_alone() {
    let (world, mut h) = setup1(boxed(53.72));
    vise(&world, &mut h, &low_vise(12.0).with_opening(53.72), 26.86, 0.0);
    restock(&world, &mut h, boxed(53.72), 2.0);
    assert_eq!(holds(&world).len(), 1);
    let lathe = camcraft_app::commands::SetSetupMachine::builtin(&world, "Setup1", "Lathe").expect("a lathe");
    h.execute(&world, lathe);
    assert!(seat_check::findings(&world).iter().all(|f| f.setup != "Setup1"), "{:?}", seat_check::findings(&world));

    let (world, mut h) = setup1(boxed(53.72));
    let clamp = cube(Point3::new(-10.0, 20.0, -5.0), Point3::new(10.0, 40.0, 34.0));
    h.execute(&world, ImportModel::from_mesh("clamp", clamp));
    h.execute(&world, TagFixture::new(&world, "clamp", Some("Setup1")).expect("marked"));
    assert!(seat_check::findings(&world).iter().all(|f| f.setup != "Setup1"), "{:?}", seat_check::findings(&world));
}

/// What the held post says has the way out: a project that posted before can be held
/// by this check.
#[test]
fn the_held_post_says_what_to_do() {
    let (world, mut h, name) = seated(false);
    restock(&world, &mut h, boxed(53.72), 2.0);
    let text = holds(&world)[0].text();
    for words in [name.as_str(), "seat it on the stock again (2.000 mm up)", "or confirm that the part is held at this height"] {
        assert!(text.contains(words), "{words}: {text}");
    }
}
