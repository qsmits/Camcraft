//! #8387 point 1: a second vise with no stock in it, when "Seat on the stock" moves the
//! vise with the part. On the same plate it goes the way of the plate, on another one
//! it goes up only, and a vise that leaves its hole is named.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

/// A plate of 40 in: room for two vises side by side.
const WIDE: (f64, f64) = (40.0 * 25.4, 20.0 * 25.4);

/// The vise with the part bolted to a wide plate, its jaws open to the raw block, 2 mm low.
fn wide(sides: bool) -> (Job, String, String) {
    let (mut j, vise, plate) = on_a(WIDE, sides, -2.0);
    bolt(&mut j, &vise, &plate, Point3::new(0.0, 26.86, -2.0));
    (j, vise, plate)
}

/// A vise with nothing in it, at `x`.
fn spare_at(j: &mut Job, x: f64) -> String {
    let cmd = InsertVise::new(&j.0, &low_vise(12.0), Some("Setup2"), VisePlacement::At(at(x, 26.86, -2.0))).expect("vise");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    name
}

/// `spare` in the first hole of `plate` that is more than 250 mm from X 0.
fn bolt_far(j: &mut Job, spare: &str, plate: &str) {
    let rows = ('A'..='T').flat_map(|r| (1..=40).map(move |c| format!("{r}{c}")));
    for hole in rows {
        let Ok(cmd) = PlaceOnPlate::new(&j.0, spare, plate, MountAt::Hole(hole), 0.0) else { continue };
        j.1.execute(&j.0, cmd);
        if pose(&j.0, spare).x.abs() > 250.0 {
            assert!(near(pose(&j.0, spare).z, -2.0), "{:?}", pose(&j.0, spare));
            return;
        }
        assert!(j.1.undo(&j.0));
    }
    panic!("no hole far from the part");
}

fn way(from: Point3, to: Point3) -> (f64, f64, f64) {
    (to.x - from.x, to.y - from.y, to.z - from.z)
}

fn is(way: (f64, f64, f64), y: f64, z: f64) -> bool {
    near(way.0, 0.0) && near(way.1, y) && near(way.2, z)
}

#[test]
fn a_spare_vise_in_the_same_plate_keeps_its_hole() {
    for (sides, y) in [(false, 0.0), (true, -2.86)] {
        let (mut j, vise, plate) = wide(sides);
        let spare = spare_at(&mut j, 500.0);
        bolt_far(&mut j, &spare, &plate);
        let (p, s) = (pose(&j.0, &plate), pose(&j.0, &spare));
        let cmd = SeatFixture::new(&j.0, &vise).expect("seats");
        assert_eq!(cmd.left(), None);
        assert_eq!(seat_it(&mut j, &vise), names(&[&vise, &plate, &spare]));
        assert!(is(way(p, pose(&j.0, &plate)), y, 2.0), "{:?}", way(p, pose(&j.0, &plate)));
        assert!(is(way(s, pose(&j.0, &spare)), y, 2.0), "{:?}", way(s, pose(&j.0, &spare)));
        for v in [&vise, &spare] {
            assert_eq!(mounted(&j.0, v).as_deref(), Some(plate.as_str()), "sides milled: {sides}");
        }
        assert!(j.1.undo(&j.0));
        assert!(is(way(s, pose(&j.0, &spare)), 0.0, 0.0) && mounted(&j.0, &spare).is_some());
    }
}

#[test]
fn a_spare_vise_that_stands_on_the_plate_goes_the_way_of_the_plate() {
    let (mut j, vise, plate) = wide(true);
    let spare = spare_at(&mut j, 400.0);
    // What lies in the spare vise goes along too.
    let pair = add(&mut j, &Accessory::Block { length: 20.0, width: 20.0, height: 10.0 }, at(400.0, 0.0, -2.0));
    let (s, b) = (pose(&j.0, &spare), pose(&j.0, &pair));
    let cmd = SeatFixture::new(&j.0, &vise).expect("seats");
    assert_eq!(cmd.left(), None);
    assert_eq!(seat_it(&mut j, &vise), names(&[&vise, &plate, &spare, &pair]));
    assert!(is(way(s, pose(&j.0, &spare)), -2.86, 2.0), "{:?}", way(s, pose(&j.0, &spare)));
    assert!(is(way(b, pose(&j.0, &pair)), -2.86, 2.0), "{:?}", way(b, pose(&j.0, &pair)));
}

/// The job with the vise on a plate of 20 in, and a spare vise in a second plate beside it.
fn two_plates() -> (Job, String, String, String, String) {
    let (mut j, vise, plate) = on_a(DEEP, true, -2.0);
    bolt(&mut j, &vise, &plate, Point3::new(0.0, 26.86, -2.0));
    let other = plate_in(&mut j, DEEP, -2.0 - base());
    j.1.execute(&j.0, MoveFixture::new(&j.0, &other, at(700.0, -150.0, -2.0 - base())).expect("move"));
    let spare = spare_at(&mut j, 1500.0);
    bolt_far(&mut j, &spare, &other);
    (j, vise, plate, spare, other)
}

#[test]
fn a_spare_vise_in_another_plate_goes_up_only_with_that_plate() {
    let (mut j, vise, plate, spare, other) = two_plates();
    let (p, o, s) = (pose(&j.0, &plate), pose(&j.0, &other), pose(&j.0, &spare));
    let cmd = SeatFixture::new(&j.0, &vise).expect("seats");
    assert_eq!(cmd.left(), None);
    assert_eq!(seat_it(&mut j, &vise), names(&[&vise, &plate, &spare, &other]));
    assert!(is(way(p, pose(&j.0, &plate)), -2.86, 2.0));
    assert!(is(way(o, pose(&j.0, &other)), 0.0, 2.0), "{:?}", way(o, pose(&j.0, &other)));
    assert!(is(way(s, pose(&j.0, &spare)), 0.0, 2.0), "{:?}", way(s, pose(&j.0, &spare)));
    assert_eq!(mounted(&j.0, &spare).as_deref(), Some(other.as_str()));
}

#[test]
fn another_plate_that_must_stay_does_not_keep_the_first_one_down() {
    let (mut j, vise, plate, spare, other) = two_plates();
    let (o, top) = (pose(&j.0, &other), -2.0 - base());
    let x = o.x + 5.0;
    mesh(&mut j, "Rail", &[(Point3::new(x, -140.0, top + 1.0), Point3::new(x + 10.0, -130.0, top + 11.0))]);
    let cmd = SeatFixture::new(&j.0, &vise).expect("seats");
    let said = cmd.left().unwrap_or_default().to_owned();
    assert!(said.contains(&format!("'{other}' stays where it is")) && said.contains("'Rail'"), "{said}");
    assert!(said.contains(&format!("'{spare}' is no longer bolted to '{other}'")), "{said}");
    assert_eq!(seat_it(&mut j, &vise), names(&[&vise, &plate, &spare]));
    assert_eq!(mounted(&j.0, &vise).as_deref(), Some(plate.as_str()));
    assert!(is(way(o, pose(&j.0, &other)), 0.0, 0.0));
}

#[test]
fn the_plate_of_the_seated_vise_that_must_stay_does_not_keep_another_one_down() {
    let (mut j, vise, plate, spare, other) = two_plates();
    let (p, o, top) = (pose(&j.0, &plate), pose(&j.0, &other), -2.0 - base());
    let (x, y) = (p.x + 5.0, p.y + 10.0);
    mesh(&mut j, "Rail", &[(Point3::new(x, y, top + 1.0), Point3::new(x + 10.0, y + 10.0, top + 11.0))]);
    let said = SeatFixture::new(&j.0, &vise).expect("seats").left().unwrap_or_default().to_owned();
    assert!(said.contains(&format!("'{plate}' stays where it is")) && said.contains("'Rail'"), "{said}");
    assert!(!said.contains(&format!("'{other}'")), "{said}");
    assert_eq!(seat_it(&mut j, &vise), names(&[&vise, &spare, &other]));
    assert!(is(way(o, pose(&j.0, &other)), 0.0, 2.0));
    assert_eq!(mounted(&j.0, &spare).as_deref(), Some(other.as_str()));
}

#[test]
fn each_vise_that_leaves_its_hole_or_its_plate_is_named() {
    for bolted in [true, false] {
        let (mut j, vise, plate) = wide(true);
        let spare = spare_at(&mut j, 400.0);
        if bolted {
            bolt_far(&mut j, &spare, &plate);
        }
        let (p, top) = (Point3::new, -2.0 - base());
        mesh(&mut j, "Clamp", &[(p(90.0, -8.0, top), p(110.0, 8.0, 27.0)), (p(27.0, -8.0, 27.0), p(110.0, 8.0, 40.0))]);
        let cmd = SeatFixture::new(&j.0, &vise).expect("seats");
        let said = cmd.left().unwrap_or_default().to_owned();
        assert!(said.contains("stands at the stock") && said.contains(&format!("'{vise}' is no longer bolted to '{plate}'")), "{said}");
        let how = if bolted { "is no longer bolted to" } else { "no longer stands on" };
        assert!(said.contains(&format!("'{spare}' {how} '{plate}'")), "{said}");
        assert_eq!(said.matches(&format!("'{spare}' ")).count(), 1, "said one time: {said}");
        assert_eq!(seat_it(&mut j, &vise), names(&[&vise, &spare]));
        assert_eq!(mounted(&j.0, &spare), None);
    }
}

#[test]
fn a_spare_vise_at_the_stock_keeps_a_plate_that_goes_sideways() {
    let (mut j, vise, plate) = wide(true);
    // Its box touches the milled stock (60 long), and the stock is not between its jaws.
    let jaw = low_vise(12.0).width;
    let spare = spare_at(&mut j, 30.0 + 0.5 * jaw);
    let cmd = SeatFixture::new(&j.0, &vise).expect("seats");
    let said = cmd.left().unwrap_or_default().to_owned();
    assert!(said.contains(&format!("'{spare}' stands at the stock")), "{said}");
    let was = pose(&j.0, &plate);
    let _ = seat_it(&mut j, &vise);
    assert!(is(way(was, pose(&j.0, &plate)), 0.0, 0.0));
}

#[test]
fn a_spare_vise_at_the_stock_goes_up_with_its_plate() {
    // Straight up the finding moves it also without the plate.
    let (mut j, vise, plate) = wide(false);
    let spare = spare_at(&mut j, 32.0 + 0.5 * low_vise(12.0).width);
    let was = pose(&j.0, &plate);
    assert_eq!(SeatFixture::new(&j.0, &vise).expect("seats").left(), None);
    assert_eq!(seat_it(&mut j, &vise), names(&[&vise, &plate, &spare]));
    assert!(is(way(was, pose(&j.0, &plate)), 0.0, 2.0));
}
