//! #8461: a vise that holds nothing, as the only workholding: what the hold says and
//! where it goes. And steel in an uncut stock from a model, whatever its shape.
//! Provenance: our own fixtures over plain clamping practice.

use super::*;

use camcraft_app::geometry::Aabb;

pub(super) fn vise_at(world: &World, h: &mut History, x: f64, y: f64, z: f64) -> String {
    let cmd = InsertVise::new(world, &low_vise(12.0).with_opening(53.72), Some("Setup2"), VisePlacement::At(at(x, y, z))).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

pub(super) fn holds(world: &World) -> Vec<seat_check::Finding> {
    of(world, Level::Hold)
}

#[test]
fn the_hold_names_the_ways_out() {
    let (world, mut h, low) = law::turned_over(RAW);
    vise_at(&world, &mut h, 300.0, 26.86, low);
    let text = holds(&world).first().expect("held").text();
    for words in ["Seat it on the stock", "delete it", "model what holds the part"] {
        assert!(text.contains(words), "{text}");
    }
    assert!(!text.contains("the part lies on the steel"), "no part lies on a parked vise: {text}");

    // Wider than the jaws open: it cannot be seated, and the text still has a way out.
    let (world, mut h, low) = law::turned_over(StockShape::Box { dx: 64.0, dy: 190.0, dz: 29.0 });
    let name = vise_at(&world, &mut h, 300.0, 26.86, low);
    let found = holds(&world);
    let text = found.first().expect("held").text();
    assert!(!found[0].seats() && text.contains("It cannot be seated") && text.contains("delete it, or model what holds the part"), "{text}");
    assert!(SeatFixture::new(&world, &name).is_err());
    h.execute(&world, camcraft_app::commands::DeleteEntity::new(&world, &name).expect("delete"));
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
}

#[test]
fn a_round_stock_is_seated_and_a_tilted_vise_is_held() {
    let (world, mut h, low) = law::turned_over(StockShape::Cylinder { diameter: 60.0, height: 29.0 });
    let name = vise_at(&world, &mut h, 300.0, 26.86, low);
    let cmd = SeatFixture::new(&world, &name).expect("jaws on the bar");
    h.execute(&world, cmd);
    assert!(holds(&world).is_empty(), "{:?}", holds(&world));

    let (world, mut h, low) = law::turned_over(RAW);
    let name = vise_at(&world, &mut h, 300.0, 26.86, low);
    let tilt = Location { pos: Point3::new(300.0, 26.86, low), rot: quat_from_axis_angle(0, 0.2) };
    h.execute(&world, camcraft_app::commands::MoveFixture::new(&world, &name, tilt).expect("tilt"));
    assert!(holds(&world).len() == 1 && holds(&world)[0].what.contains("tilted"), "{:?}", holds(&world));
}

#[test]
fn two_vises_that_hold_nothing_are_held_until_one_has_the_part() {
    let (world, mut h, low) = law::turned_over(RAW);
    let one = vise_at(&world, &mut h, 300.0, 26.86, low);
    let two = vise_at(&world, &mut h, -300.0, 26.86, low);
    assert_eq!(holds(&world).len(), 2, "{:?}", holds(&world));
    let cmd = SeatFixture::new(&world, &one).expect("seats");
    h.execute(&world, cmd);
    let found = seat_check::findings(&world);
    assert!(found.len() == 1 && found[0].fixture == two && found[0].level == Level::Note, "{found:?}");
}

/// Corners in Y and Z, and the triangles that close the ends over them.
type Ring = Vec<(f64, f64)>;
type Ends = Vec<[usize; 3]>;

/// A closed prism over `ring` (Y, Z), from X `x0` to `x1`; `tris` cut its ends.
fn prism(ring: &[(f64, f64)], tris: &[[usize; 3]], x0: f64, x1: f64) -> Vec<Triangle> {
    let n = ring.len();
    let p = |x: f64, i: usize| Point3::new(x, ring[i % n].0, ring[i % n].1);
    let mut t = Vec::new();
    for i in 0..n {
        t.push(Triangle::new(p(x0, i), p(x0, i + 1), p(x1, i + 1)));
        t.push(Triangle::new(p(x0, i), p(x1, i + 1), p(x1, i)));
    }
    for &[a, b, c] in tris {
        t.push(Triangle::new(p(x1, a), p(x1, b), p(x1, c)));
        t.push(Triangle::new(p(x0, a), p(x0, c), p(x0, b)));
    }
    t
}

fn inside(world: &World, h: &mut History, t: Vec<Triangle>) -> bool {
    h.execute(world, ImportModel::from_mesh("Steel", Mesh::from_facets(t)));
    h.execute(world, TagFixture::new(world, "Steel", Some("Setup2")).expect("tag"));
    holds(world).iter().any(|f| f.fixture == "Steel")
}

/// In a bar that lies, 60 across: each body all inside it, and the same beside it.
#[test]
fn steel_of_each_shape_is_found_all_inside_a_bar() {
    let round: Vec<(f64, f64)> = (0..80).map(|k| (std::f64::consts::TAU * f64::from(k) / 80.0).sin_cos()).map(|(s, c)| (4.0 * c, 4.0 * s)).collect();
    let fan: Vec<[usize; 3]> = (1..79).map(|k| [0, k, k + 1]).collect();
    let shapes: [(&str, Ring, Ends); 3] = [
        ("a wedge", vec![(-4.0, -4.0), (4.0, -4.0), (4.0, 4.0)], vec![[0, 1, 2]]),
        ("an L", vec![(-4.0, -4.0), (4.0, -4.0), (4.0, -1.0), (-1.0, -1.0), (-1.0, 4.0), (-4.0, 4.0)], vec![[0, 1, 2], [0, 2, 3], [0, 3, 5], [3, 4, 5]]),
        ("80 sides", round, fan),
    ];
    for (what, ring, tris) in shapes {
        for (beside, held) in [(0.0, true), (60.0, false)] {
            let (world, mut h, all): (World, History, Aabb) = uncut::lying(60.0, 120.0);
            let (y, z) = (0.5 * (all.min.y + all.max.y) + beside, 0.5 * (all.min.z + all.max.z));
            let ring: Vec<_> = ring.iter().map(|p| (p.0 + y, p.1 + z)).collect();
            assert_eq!(inside(&world, &mut h, prism(&ring, &tris, -10.0, 10.0)), held, "{what}, {beside} beside: {:?}", holds(&world));
        }
    }
}

/// A stock from an open mesh does not tell in from out: that is said, not passed.
#[test]
fn an_open_stock_is_never_silent_about_steel_in_it() {
    let mut open = cube(Point3::new(-30.0, -24.0, 0.0), Point3::new(30.0, 24.0, 27.0)).facets.to_vec();
    open.pop();
    let (world, mut h) = bare(Some(Mesh::from_facets(open)), Some(AlignPreset::FlipX), StockShape::FromModel { source: "part".into() });
    activate(&world, &mut h, "Setup2");
    let wedge = prism(&[(-4.0, 9.0), (4.0, 9.0), (4.0, 17.0)], &[[0, 1, 2]], -10.0, 10.0);
    h.execute(&world, ImportModel::from_mesh("Steel", Mesh::from_facets(wedge)));
    h.execute(&world, TagFixture::new(&world, "Steel", Some("Setup2")).expect("tag"));
    let found = seat_check::findings(&world);
    assert!(found.iter().any(|f| f.fixture == "Steel" && f.level != Level::Note), "{found:?}");
}
