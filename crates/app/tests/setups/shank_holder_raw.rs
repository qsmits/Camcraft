//! A shank holder under a stock that no setup ahead cut: the raw box, a round
//! bar, a stock from a model. The stock, the part or the holder changes after
//! the holder was placed: a gap or steel at the end of its shank holds the
//! post by name, and one command seats it again. No other fixture is judged
//! against a setup's own stock here.

use super::*;
use camcraft_app::commands::{DeleteEntity, InsertVise, SeatFixture, VisePlacement, from_euler_degrees};
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::seat_check::{self, Finding, Level};
use camcraft_app::{setup, vise};

const SETUP: Option<&str> = Some("Setup1");

fn box_at(z: f64, dz: f64) -> (StockShape, Location) {
    (StockShape::Box { dx: 30.0, dy: 20.0, dz }, Location { pos: Point3::new(115.0, 60.0, z), rot: IDENTITY_Q })
}

fn set(world: &World, h: &mut History, (shape, at): (StockShape, Location)) {
    h.execute(world, SetStock::new(world, shape, at).expect("stock"));
}

fn found(world: &World) -> Option<Finding> {
    let mut all = seat_check::findings(world);
    assert!(all.len() <= 1, "{all:?}");
    all.pop()
}

fn held_at_the_post(world: &World) -> bool {
    posting::verification_gate(world).iter().any(|p| p.contains(HOLDER) && p.contains("the end of its shank"))
}

/// The stock goes `up` over the shank's end: named, the post is held, one
/// step seats it, and the undo gives the gap back.
fn assert_off_by(world: &World, h: &mut History, up: f64, what: &str) {
    let f = found(world).unwrap_or_else(|| panic!("{what}: {up} mm off is silent"));
    assert_eq!((f.fixture.as_str(), f.setup.as_str(), f.level), (HOLDER, "Setup1", Level::Hold), "{what}: {}", f.text());
    assert!((f.up - up).abs() < 1e-6, "{what}: {up} asked, {} found", f.up);
    assert!(f.text().contains("the stock of 'Setup1'") && f.hang.is_none(), "{what}: {}", f.text());
    assert!(held_at_the_post(world), "{what}: the post is held");
    h.execute(world, SeatFixture::new(world, HOLDER).unwrap_or_else(|e| panic!("{what}: {e}")));
    assert_eq!(found(world), None, "{what}: seated");
    assert!(!held_at_the_post(world), "{what}: free again");
    assert!(h.undo(world));
    assert!(found(world).is_some(), "{what}: one undo step");
}

/// The fault of the walk: "Add bottom" from 2 to 0 took the stock 2 mm off
/// the shank, and nothing said so.
#[test]
fn a_raw_stock_that_leaves_the_shank_holds_the_post() {
    let (world, mut h) = job();
    place(&world, &mut h, ShankHolder::generic());
    face(&world, &mut h, "Face1", 18.0);
    assert_eq!(found(&world), None, "seated");
    for (z, dz) in [(9.0, 10.0), (4.0, 15.0), (7.1, 11.9)] {
        set(&world, &mut h, box_at(z, dz));
        h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
        assert_off_by(&world, &mut h, z - 7.0, "the bottom of the box");
        assert!(h.undo(&world) && h.undo(&world));
        assert_eq!(found(&world), None, "back on the shank");
    }
    // More on the sides or on the top leaves the face where it is.
    set(&world, &mut h, (StockShape::Box { dx: 50.0, dy: 44.0, dz: 20.0 }, box_at(7.0, 1.0).1));
    assert_eq!(found(&world), None, "wider and higher");
}

/// The holder itself moves, tilts, or stands beside the stock.
#[test]
fn a_holder_that_leaves_its_raw_stock_is_named() {
    let (world, mut h) = job();
    place(&world, &mut h, ShankHolder::generic());
    face(&world, &mut h, "Face1", 18.0);
    let at = pose(&world).pos;
    let mut put = |x: f64, z: f64, rot| {
        h.execute(&world, MoveFixture::locating(&world, HOLDER, Location { pos: Point3::new(at.x + x, at.y, at.z + z), rot }).expect("move"));
        found(&world)
    };
    assert!(put(0.0, -2.0, IDENTITY_Q).is_some_and(|f| f.level == Level::Hold && (f.up - 2.0).abs() < 1e-6));
    assert_eq!(put(5.0, 0.0, IDENTITY_Q), None, "off the middle, on the face");
    let f = put(80.0, 0.0, IDENTITY_Q).expect("beside");
    assert!(f.level == Level::Hold && f.seats() && f.text().contains("no stock stands over"), "{}", f.text());
    let f = put(0.0, 0.0, from_euler_degrees([90.0, 0.0, 0.0]).expect("turn")).expect("tilted");
    assert!(f.level == Level::Hold && !f.seats() && f.text().contains("tilted"), "{}", f.text());
}

/// A round bar: upright, its end; lying, the line that it touches, which is
/// the lowest of the bar over the shank.
#[test]
fn a_round_bar_is_judged_at_what_lies_on_the_shank() {
    let bar = StockShape::Cylinder { diameter: 40.0, height: 60.0 };
    for (what, rot, z) in [("upright", [0.0, 0.0, 0.0], -40.0), ("lying", [0.0, 90.0, 0.0], 0.0)] {
        let (world, mut h) = job();
        let at = |z: f64| Location { pos: Point3::new(115.0, 60.0, z), rot: from_euler_degrees(rot).expect("turn") };
        set(&world, &mut h, (bar.clone(), at(z)));
        place(&world, &mut h, ShankHolder::generic());
        assert!((pose(&world).pos.z - stock(&world).min.z).abs() < 1e-6, "{what}");
        // A lying bar lies on the end with one line of it.
        let said = |w: &World| found(w).map(|f| (f.level, f.text().contains("only a small part of the end")));
        let seated = (what == "lying").then_some((Level::Unchecked, true));
        assert_eq!(said(&world), seated, "{what}: seated");
        face(&world, &mut h, "Face1", stock(&world).max.z - 4.0);
        for up in [2.0, -1.5] {
            set(&world, &mut h, (bar.clone(), at(z + up)));
            h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
            let f = found(&world).expect("off");
            assert!(f.level == Level::Hold && (f.up - up).abs() < 1e-6 && held_at_the_post(&world), "{what}: {}", f.text());
            h.execute(&world, SeatFixture::new(&world, HOLDER).expect("seat"));
            assert_eq!(said(&world), seated, "{what}: seated again");
            assert!(h.undo(&world) && h.undo(&world) && h.undo(&world));
        }
    }
}

/// A plate 40 x 40 x 10 with feet of 4 mm under two of its sides.
fn footed() -> Mesh {
    let mut t: Vec<Triangle> = Vec::new();
    for (lo, hi) in [((0.0, 0.0, 4.0), (40.0, 40.0, 14.0)), ((0.0, 0.0, 0.0), (5.0, 40.0, 4.0)), ((35.0, 0.0, 0.0), (40.0, 40.0, 4.0))] {
        t.extend(cube(Point3::new(lo.0, lo.1, lo.2), Point3::new(hi.0, hi.1, hi.2)).facets.iter().copied());
    }
    Mesh::from_facets(t)
}

/// A stock from a model: the shank goes to the face over it, not to the
/// lowest point of the box, and a part that moves takes the stock along.
#[test]
fn a_stock_from_a_model_is_judged_at_the_face_over_the_shank() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("blank", footed()));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let from = |z: f64| (StockShape::FromModel { source: "blank".into() }, Location { pos: Point3::new(0.0, 0.0, z), rot: IDENTITY_Q });
    set(&world, &mut h, from(0.0));
    place(&world, &mut h, ShankHolder::generic());
    assert!((pose(&world).pos.z - 4.0).abs() < 1e-9, "at the plate, 4 over the feet: {:?}", pose(&world));
    assert_eq!(found(&world), None);
    face(&world, &mut h, "Face1", 13.0);
    set(&world, &mut h, from(2.0));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    assert_off_by(&world, &mut h, 2.0, "the model goes up");
}

/// Another orientation of the part gives the stock another underside.
#[test]
fn a_part_that_is_turned_over_after_the_holder_is_judged_again() {
    let (world, mut h) = job();
    place(&world, &mut h, ShankHolder::generic());
    let tip = AlignPartToSetup::turn_by(&world, "Setup1", [90.0, 0.0, 0.0], TurnPivot::PartCentre).expect("tip");
    h.execute(&world, tip);
    let up = stock(&world).min.z - pose(&world).pos.z;
    assert!(up.abs() > 1.0, "20 high now, 12 before: {up}");
    let f = found(&world).expect("the turned stock is off the shank");
    assert!(f.level == Level::Hold && (f.up - up).abs() < 1e-6, "{}", f.text());
    h.execute(&world, SeatFixture::new(&world, HOLDER).expect("seat"));
    // It is 12 deep now, under an end 20 across: seated, and that is said.
    let f = found(&world).expect("in part");
    assert!(f.level == Level::Unchecked && f.text().contains("only three quarters"), "{}", f.text());
}

/// Without a stock the seat is not known, and that holds; a vise that has the
/// part makes a holder beside it a spare one.
#[test]
fn no_stock_holds_and_a_spare_holder_is_a_note() {
    let (world, mut h) = job();
    place(&world, &mut h, ShankHolder::generic());
    h.execute(&world, DeleteEntity::new(&world, &setup::stock_entity_name(&world, SETUP)).expect("delete"));
    let f = found(&world).expect("named");
    assert!(f.level == Level::Hold && f.text().contains("has no stock"), "{}", f.text());
    assert!(h.undo(&world));

    let aside = Location { pos: Point3::new(400.0, 0.0, 0.0), rot: IDENTITY_Q };
    h.execute(&world, MoveFixture::locating(&world, HOLDER, aside).expect("aside"));
    assert!(found(&world).is_some_and(|f| f.level == Level::Hold), "nothing has the part");
    let v = vise::size("125 mm").expect("125").half_open();
    h.execute(&world, InsertVise::new(&world, &v, SETUP, VisePlacement::FitStock).expect("vise"));
    assert!(found(&world).is_some_and(|f| f.level == Level::Note), "the vise has it");
}

/// A document with no declared setup has a stock and a program too.
#[test]
fn the_unnamed_setup_is_judged_too() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(100.0, 50.0, 7.0), Point3::new(130.0, 70.0, 19.0))));
    set(&world, &mut h, box_at(7.0, 12.0));
    let cmd = InsertAccessory::new(&world, &Accessory::ShankHolder(ShankHolder::generic()), None, AccessoryPlacement::OnStock);
    h.execute(&world, cmd.expect("fits"));
    assert_eq!(found(&world), None);
    face(&world, &mut h, "Face1", 18.0);
    set(&world, &mut h, box_at(9.0, 10.0));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    let f = found(&world).expect("off");
    assert!(f.level == Level::Hold && !f.text().contains("''"), "{}", f.text());
    assert!(held_at_the_post(&world));
}

/// How much of the round end (20 across) is under the part (30 long in X):
/// all of it is right, a part of it is said, an axis beside it carries
/// nothing and holds the post.
#[test]
fn the_end_of_the_shank_is_judged_by_what_of_it_is_under_the_part() {
    let (world, mut h) = job();
    place(&world, &mut h, ShankHolder::generic());
    face(&world, &mut h, "Face1", 18.0);
    let at = pose(&world).pos;
    let mut off = |x: f64| {
        h.execute(&world, MoveFixture::locating(&world, HOLDER, Location { pos: Point3::new(at.x + x, at.y, at.z), rot: IDENTITY_Q }).expect("move"));
        let gate = posting::verification_report(&world);
        let warned = gate.warnings.iter().any(|w| w.message.contains("of the end of its shank touches the stock of 'Setup1'"));
        (found(&world), gate.problems.iter().any(|p| p.contains(HOLDER)), warned)
    };
    assert_eq!(off(4.9), (None, false, false), "the full end, near the edge");
    for (x, words) in [(10.0, "only three quarters"), (15.0, "only half")] {
        let (f, held, warned) = off(x);
        let f = f.expect("in part");
        assert!(f.level == Level::Unchecked && f.text().contains(words), "{x}: {}", f.text());
        assert!(!held && warned, "{x}: the post says it and goes out");
    }
    for x in [20.0, 24.0] {
        let (f, held, _) = off(x);
        let f = f.expect("beside");
        assert!(f.level == Level::Hold && f.seats() && f.text().contains("stands beside the stock of 'Setup1'"), "{x}: {}", f.text());
        assert!(held, "{x}");
    }
    h.execute(&world, SeatFixture::new(&world, HOLDER).expect("seat"));
    assert_eq!(found(&world), None, "in the middle again");
}

/// A 40 x 40 x 10 stock with a square through hole of `w` in its middle.
fn holed(w: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let (a, b) = (20.0 - 0.5 * w, 20.0 + 0.5 * w);
    let mut t: Vec<Triangle> = Vec::new();
    for (x0, y0, x1, y1) in [(0.0, 0.0, 40.0, a), (0.0, b, 40.0, 40.0), (0.0, a, a, b), (b, a, 40.0, b)] {
        t.extend(cube(Point3::new(x0, y0, 0.0), Point3::new(x1, y1, 10.0)).facets.iter().copied());
    }
    h.execute(&world, ImportModel::from_mesh("blank", Mesh::from_facets(t)));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    set(&world, &mut h, (StockShape::FromModel { source: "blank".into() }, Location::default()));
    (world, h)
}

/// A hole over the axis: one that the bolt goes through leaves a rim that
/// carries, and that is said; one wider than the shank leaves nothing.
#[test]
fn a_through_hole_over_the_axis_carries_by_its_rim_or_not_at_all() {
    let (world, mut h) = holed(9.0);
    place(&world, &mut h, ShankHolder::generic());
    let f = found(&world).expect("the hole is said");
    assert!(f.level == Level::Unchecked && f.text().contains("only three quarters"), "{}", f.text());

    let (world, mut h) = holed(24.0);
    let holder = Accessory::ShankHolder(ShankHolder::generic());
    let why = InsertAccessory::new(&world, &holder, SETUP, AccessoryPlacement::OnStock).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains("place the holder by position"), "{why}");
    let mid = Location { pos: Point3::new(20.0, 20.0, 0.0), rot: IDENTITY_Q };
    h.execute(&world, InsertAccessory::new(&world, &holder, SETUP, AccessoryPlacement::At(mid)).expect("by position"));
    let f = found(&world).expect("nothing over it");
    assert!(f.level == Level::Hold && !f.seats() && f.text().contains("no stock stands over"), "{}", f.text());
}
