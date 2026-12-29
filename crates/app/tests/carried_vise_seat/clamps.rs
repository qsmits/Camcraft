//! #8387: a strap clamp with air under it, or with stock in its strap, is named with the
//! distance. The own block is 64 x 53.72 x 29, Z 0 to 29; the stock that is taken over is
//! turned, Z 0 to 27.
//! Provenance: our own fixtures over plain clamping practice.

use super::own_model::{blank, on};
use super::own_moved::{import, said};
use super::own_stock::{Job, block as slab, hold, holds, own, stock};
use super::*;

use camcraft_app::commands::{MoveFixture, SetAccessory};

const LOOSE: &str = "fixture_clamp_loose";

pub(super) fn turned(x: f64, y: f64, deg: f64) -> Location {
    Location { rot: quat_from_axis_angle(2, deg.to_radians()), ..at(x, y, 0.0) }
}

pub(super) fn clamp(j: &mut Job, a: &Accessory, to: Location) -> String {
    let cmd = InsertAccessory::new(&j.0, a, None, AccessoryPlacement::At(to)).expect("clamp");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    name
}

/// Two clamps from the two sides, 10 mm on the block.
fn two(j: &mut Job, height: f64) -> [String; 2] {
    [clamp(j, &strap(height), turned(22.0, 0.0, 0.0)), clamp(j, &strap(height), turned(-22.0, 0.0, 180.0))]
}

fn quiet(world: &World, what: &str) {
    assert!(seat_check::findings(world).is_empty(), "{what}: {:?}", seat_check::findings(world));
}

/// The stock is 2 mm lower than before, and the straps stayed.
#[test]
fn clamps_over_a_lower_stock_hold_the_post_until_they_are_set() {
    for declared in [true, false] {
        let mut j = own(declared);
        let names = two(&mut j, 29.0);
        quiet(&j.0, "as placed");
        stock(&mut j, slab(53.72, 27.0), 0.0);
        op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(26.5));
        let all = holds(&j.0);
        assert!(all.len() == 2 && all.iter().all(|t| t.contains("2.000 mm over the stock") && t.contains("clamp height to 27.000 mm")), "{all:?}");
        let gate = posting::verification_gate(&j.0);
        assert!(all.iter().all(|t| gate.contains(t)), "{gate:?}");
        assert!(posting::post_setup_unwritten(&j.0).is_err());
        let why = SeatFixture::new(&j.0, &names[0]).err().expect("refused").to_string();
        assert!(why.contains("clamp height to 27.000 mm"), "{why}");
        // The first clamp as told: it presses, and the second one is a warning.
        j.1.execute(&j.0, SetAccessory::new(&j.0, &names[0], strap(27.0)).expect("set"));
        let warned = said(&j.0);
        assert!(holds(&j.0).is_empty() && warned.len() == 1 && warned[0].contains(&names[1]) && warned[0].contains("2.000 mm"), "{warned:?}");
        j.1.execute(&j.0, SetAccessory::new(&j.0, &names[1], strap(27.0)).expect("set"));
        quiet(&j.0, "both set");
    }
}

/// Beside a vise that has the stock, or an imported fixture at it, it is a warning that
/// the gate and the written program say.
#[test]
fn a_loose_clamp_beside_what_can_have_the_stock_is_a_warning() {
    for vise in [true, false] {
        let mut j = own(true);
        if vise {
            hold(&mut j, false);
        } else {
            import(&mut j, "Riser", Point3::new(-20.0, -20.0, -20.0), Point3::new(20.0, 20.0, 0.0));
        }
        let name = clamp(&mut j, &strap(31.0), turned(22.0, 0.0, 0.0));
        op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(28.5));
        let warned = said(&j.0);
        assert!(holds(&j.0).is_empty() && warned.len() == 1 && warned[0].contains(&name) && warned[0].contains("2.000 mm over"), "{vise}: {warned:?}");
        let report = posting::verification_report(&j.0);
        assert!(report.warnings.iter().any(|w| w.kind == LOOSE && w.op == "Top" && w.message == warned[0]), "{vise}: {:?}", report.warnings);
    }
}

/// The clamp presses on a block at its height, and the stock is lower than that block.
#[test]
fn a_clamp_that_lies_on_a_block_beside_a_lower_stock_names_the_block() {
    let mut j = own(true);
    // The strap is 31.75 wide: half of it is over a block at the side of the stock.
    let to = turned(22.0, 26.86, 0.0);
    clamp(&mut j, &strap(31.0), to);
    j.1.execute(&j.0, InsertAccessory::new(&j.0, &block(31.0), None, AccessoryPlacement::At(at(30.0, 36.86, 0.0))).expect("block"));
    let warned = said(&j.0);
    assert!(holds(&j.0).is_empty() && warned.iter().any(|t| t.contains("2.000 mm over the stock") && t.contains("presses on '")), "{warned:?}");
}

/// Stock in the strap of a stock that is taken over and cut: a hold with the depth. An
/// uncut stock had a hold before: it keeps the one line, and the depth is in it.
#[test]
fn stock_in_the_strap_holds_the_post_with_the_depth() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let name = put(&world, &mut h, &strap(27.0 - 12.36), at(22.0, 0.0, 0.0));
    op(&world, &mut h, "Outline", part(), contour(27.0, 13.0));
    let found = of(&world, Level::Hold);
    assert!(found.len() == 1 && found[0].fixture == name && found[0].what.contains("12.360 mm in its strap"), "{found:?}");
    assert!(posting::verification_gate(&world).contains(&found[0].text()));

    let mut j = own(true);
    clamp(&mut j, &strap(29.0 - 12.36), turned(22.0, 0.0, 0.0));
    let all = holds(&j.0);
    assert!(all.len() == 1 && all[0].contains("a part of it stands inside the stock") && all[0].contains("12.360 mm in its strap"), "{all:?}");
}

/// A touch is quiet, at each angle and on a narrow overlap; 0.03 mm is not a touch: it
/// holds the post with its number.
#[test]
fn a_clamp_that_touches_is_quiet() {
    for deg in [0.0, 37.0, 90.0] {
        // The toe `on` mm over the side at X 32, or a corner of it at another angle.
        for on in [10.0, 0.3] {
            for (off, words) in [(0.0, None), (0.015, None), (-0.015, None), (0.03, Some("0.030 mm over")), (-0.03, Some("0.030 mm in its strap"))] {
                let right = |world: &World, what: &str| {
                    let found = seat_check::findings(world);
                    let ok = words.map_or(found.is_empty(), |w| found.len() == 1 && found[0].level == Level::Hold && found[0].what.contains(w));
                    assert!(ok, "{what} {deg} {on} {off}: {found:?}");
                };
                let mut j = own(true);
                let to = if deg == 90.0 { turned(0.0, 26.86 - on, deg) } else { turned(32.0 - on, 0.0, deg) };
                clamp(&mut j, &strap(29.0 + off), to);
                right(&j.0, "own");
                let (world, mut h) = job(false, Some(AlignPreset::FlipX));
                put(&world, &mut h, &strap(27.0 + off), to);
                right(&world, "taken");
            }
        }
    }
}

/// An old project can keep the sizes of a clamp beside another shape (#9682). The sizes
/// would touch: they are no answer for that shape, and it does not excuse a loose clamp.
#[test]
fn a_clamp_that_is_drawn_with_another_shape_is_not_read_from_its_sizes() {
    let mut j = own(true);
    let name = clamp(&mut j, &strap(29.0), turned(22.0, 0.0, 0.0));
    quiet(&j.0, "as built");
    let e = camcraft_app::model::find_by_name(&j.0, &name).expect("clamp");
    camcraft_app::model::set_facets(&j.0, &e, cube(Point3::new(0.0, -10.0, 100.0), Point3::new(40.0, 10.0, 120.0)).facets);
    let warned = said(&j.0);
    assert!(holds(&j.0).is_empty() && warned.len() == 1 && warned[0].contains(&name) && warned[0].contains("another shape"), "{warned:?}");
    let other = clamp(&mut j, &strap(31.0), turned(-22.0, 0.0, 180.0));
    let all = holds(&j.0);
    assert!(all.len() == 1 && all[0].contains(&other) && all[0].contains("2.000 mm over the stock"), "{all:?}");
}

/// A closed profile in X and Z, 60 long in Y, with its caps in the triangles `caps`.
fn prism(points: &[(f64, f64)], caps: &[[usize; 3]]) -> Mesh {
    let p = |i: usize, y: f64| Point3::new(points[i].0, y, points[i].1);
    let mut t = Vec::new();
    for [a, b, c] in caps {
        t.push(Triangle::new(p(*a, -30.0), p(*b, -30.0), p(*c, -30.0)));
        t.push(Triangle::new(p(*a, 30.0), p(*c, 30.0), p(*b, 30.0)));
    }
    for i in 0..points.len() {
        let k = (i + 1) % points.len();
        t.push(Triangle::new(p(i, -30.0), p(i, 30.0), p(k, 30.0)));
        t.push(Triangle::new(p(i, -30.0), p(k, 30.0), p(k, -30.0)));
    }
    Mesh::from_facets(t)
}

fn from_model(mesh: Mesh) -> Job {
    let mut j = own(true);
    j.1.execute(&j.0, ImportModel::from_mesh("billet", mesh));
    stock(&mut j, StockShape::FromModel { source: "billet".into() }, 0.0);
    j
}

/// A strap 0.5 mm wide, for 2 mm on a model stock: the scan for steel in such a stock
/// reads each 0.002 mm of the area that they share, and a usual strap spends its budget.
fn slim(height: f64, thick: f64) -> Accessory {
    let dims = [("stud_diameter", 0.2), ("strap_width", 0.5), ("strap_thickness", thick)];
    dims.iter().fold(strap(height), |a, (name, v)| a.with_dim(name, *v).expect("slim"))
}

#[test]
fn a_sloped_face_touches_at_its_high_end_and_a_slot_at_its_floor() {
    // The top falls from Z 29 at X -32 to Z 25 at X 32.
    let mut j = from_model(prism(&[(-32.0, 0.0), (32.0, 0.0), (32.0, 25.0), (-32.0, 29.0)], &[[0, 1, 2], [0, 2, 3]]));
    let toe = 29.0 - 4.0 * 62.0 / 64.0;
    for (up, words) in [(0.0, None), (1.0, Some("1.00"))] {
        clamp(&mut j, &slim(toe + up, 15.875), turned(30.0, 0.0, 0.0));
        let t0 = std::time::Instant::now();
        let all = holds(&j.0);
        eprintln!("PROBE holds {:?} {:?}", t0.elapsed(), seat_check::findings(&j.0));
        assert!(words.map_or(all.is_empty(), |w| all.len() == 1 && all[0].contains(w)), "slope {up}: {all:?}");
        assert!(j.1.undo(&j.0));
    }
    // A slot in the side at X 32, 20 deep, from Z 10 to Z 20.
    let points = [(-32.0, 0.0), (32.0, 0.0), (32.0, 10.0), (12.0, 10.0), (12.0, 20.0), (32.0, 20.0), (32.0, 29.0), (-32.0, 29.0)];
    let mut j = from_model(prism(&points, &[[0, 1, 3], [1, 2, 3], [0, 3, 7], [3, 4, 7], [4, 6, 7], [4, 5, 6]]));
    for (height, words) in [(10.0, None), (11.0, Some("1.000 mm over the stock")), (15.0, Some("1.000 mm in its strap"))] {
        clamp(&mut j, &slim(height, 6.0), turned(30.0, 0.0, 0.0));
        let t0 = std::time::Instant::now();
        let all = holds(&j.0);
        eprintln!("PROBE holds {:?} {:?}", t0.elapsed(), seat_check::findings(&j.0));
        assert!(words.map_or(all.is_empty(), |w| all.len() == 1 && all[0].contains(w)), "slot {height}: {all:?}");
        assert!(j.1.undo(&j.0));
    }
}

/// Beside the stock: a warning with the distance, a note beside a vise that has the
/// stock, and no word on a clamp that holds a fixture down.
#[test]
fn a_clamp_beside_the_stock_is_named_unless_it_holds_a_fixture() {
    let mut j = own(true);
    clamp(&mut j, &strap(29.0), turned(82.0, 0.0, 0.0));
    let warned = said(&j.0);
    assert!(holds(&j.0).is_empty() && warned.len() == 1 && warned[0].contains("50.000 mm beside it"), "{warned:?}");
    hold(&mut j, false);
    let found = seat_check::findings(&j.0);
    assert!(found.len() == 1 && found[0].level == Level::Note && found[0].what.contains("no stock is under its strap"), "{found:?}");

    let mut j = own(true);
    clamp(&mut j, &strap(20.0), turned(82.0, 0.0, 0.0));
    j.1.execute(&j.0, InsertAccessory::new(&j.0, &block(20.0), None, AccessoryPlacement::At(at(85.0, 0.0, 0.0))).expect("block"));
    assert!(!seat_check::findings(&j.0).iter().any(|f| f.kind == LOOSE), "{:?}", seat_check::findings(&j.0));
}

#[test]
fn a_tilted_clamp_and_a_stock_that_waits_are_said_and_no_stock_says_nothing() {
    let mut j = own(true);
    let name = clamp(&mut j, &strap(29.0), turned(22.0, 0.0, 0.0));
    let tilt = Location { rot: quat_from_axis_angle(0, 0.1), ..at(22.0, 0.0, 0.0) };
    j.1.execute(&j.0, MoveFixture::new(&j.0, &name, tilt).expect("tilt"));
    assert!(said(&j.0).iter().any(|t| t.contains("it is tilted")), "{:?}", seat_check::findings(&j.0));

    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let name = put(&world, &mut h, &strap(29.0), at(22.0, 0.0, 0.0));
    activate(&world, &mut h, "Setup1");
    h.execute(&world, EditOperationParams::new(&world, "Top", face(26.0)).expect("edit"));
    let found = seat_check::findings(&world);
    assert!(found.len() == 1 && found[0].fixture == name && found[0].what.contains("Top has no current toolpath"), "{found:?}");

    let world = new_world();
    let mut h = History::default();
    h.execute(&world, InsertAccessory::new(&world, &strap(29.0), None, AccessoryPlacement::At(at(0.0, 0.0, 0.0))).expect("clamp"));
    quiet(&world, "no stock");
}

/// A stock 250 long that is taken over and read from the grid, and its top.
pub(super) fn grid() -> (World, History, f64) {
    let (world, mut h) = bare(None, Some(AlignPreset::FlipX), RAW);
    activate(&world, &mut h, "Setup1");
    h.execute(&world, ImportModel::from_mesh("billet", Mesh::from_facets(blank(250.0))));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "billet".into() }, Location::default()).expect("stock"));
    activate(&world, &mut h, "Setup2");
    let stock = held_stock::rough(&world, Some("Setup2")).expect("known").expect("taken over");
    let top = stock.whole().expect("box").max.z;
    assert!(!stock.exact() && stock.cell() > 0.2, "the test needs a stock that is read from the grid: {}", stock.cell());
    (world, h, top)
}

/// A stock whose sides are read from a grid. Its own surface is known in its own setup, so
/// a gap under one cell is held there. Taken over, such a gap is said with its number, a
/// wide one is held, and a touch is quiet.
#[test]
fn a_gap_over_a_stock_that_is_read_from_a_grid_is_never_silent() {
    for (gap, held) in [(0.0, false), (0.2, true)] {
        let mut j = on(blank(250.0));
        clamp(&mut j, &strap(29.0 + gap), turned(115.0, 0.0, 0.0));
        let all = holds(&j.0);
        assert!(if held { all.len() == 1 && all[0].contains("0.200 mm over") } else { seat_check::findings(&j.0).is_empty() }, "{gap}: {all:?}");
    }
    let (world, mut h, top) = grid();
    for (gap, level, words) in [(0.0, None, ""), (0.2, Some(Level::Unchecked), "0.200 mm under its strap"), (5.0, Some(Level::Hold), "5.000 mm over")] {
        put(&world, &mut h, &strap(29.0), at(115.0, 0.0, top - 29.0 + gap));
        let found: Vec<_> = seat_check::findings(&world).into_iter().filter(|f| f.fixture.contains("lamp")).collect();
        assert!(level.map_or(found.is_empty(), |l| found.len() == 1 && found[0].level == l && found[0].what.contains(words)), "{gap}: {found:?}");
        assert!(h.undo(&world));
    }
}
