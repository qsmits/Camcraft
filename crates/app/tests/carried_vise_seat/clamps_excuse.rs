//! #8387: a strap clamp that does not press excuses nothing: no lost vise or chuck, and
//! no other loose clamp. A wall that comes into the strap from its side is found.
//! Provenance: our own fixtures over plain clamping practice.

use super::super::one_rule::framed;
use super::alone::vise_at;
use super::clamps::{clamp, grid, turned};
use super::own_moved::{import, said};
use super::own_stock::{Job, VISE, block as slab, hold, holds, own, stock};
use super::skin::milled;
use super::*;

use camcraft_app::commands::MoveFixture;

/// The own block, and a vise or a chuck that lost it.
pub(super) fn lost(vise: bool) -> (Job, String) {
    let mut j = own(true);
    let far = at(500.0, 0.0, 0.0);
    let name = if vise {
        hold(&mut j, false);
        j.1.execute(&j.0, MoveFixture::new(&j.0, VISE, far).expect("away"));
        VISE.to_owned()
    } else {
        clamp(&mut j, &Accessory::default_of("three_jaw_chuck").expect("chuck"), far)
    };
    (j, name)
}

pub(super) fn level(world: &World, name: &str) -> Vec<Level> {
    seat_check::findings(world).iter().filter(|f| f.fixture == name).map(|f| f.level).collect()
}

#[test]
fn a_clamp_that_does_not_press_excuses_no_lost_vise_or_chuck() {
    for vise in [true, false] {
        // The toe of the last one is 152.4 mm off, and its heel block touches the stock.
        // The last word is the level of the clamp: what lost the stock excuses no clamp too.
        let rows = [
            ("beside", 29.0, 32.03, 0.0, Level::Unchecked),
            ("over", 31.0, 22.0, 0.0, Level::Hold),
            ("in it", 25.0, 22.0, 0.0, Level::Hold),
            ("its heel", 25.4, 184.4, 180.0, Level::Unchecked),
        ];
        for (what, height, x, deg, right) in rows {
            let (mut j, name) = lost(vise);
            let strap_name = clamp(&mut j, &strap(height), turned(x, 0.0, deg));
            if deg > 0.0 {
                // The strap presses on a block out there.
                clamp(&mut j, &block(25.4), at(175.0, 0.0, 0.0));
            }
            op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(28.5));
            assert_eq!(level(&j.0, &name), [Level::Hold], "{vise} {what}: {:?}", seat_check::findings(&j.0));
            assert_eq!(level(&j.0, &strap_name), [right], "{vise} {what}: {:?}", seat_check::findings(&j.0));
            assert!(posting::post_setup_unwritten(&j.0).is_err(), "{vise} {what}: it posts");
        }
        // One that presses, and one that is not read: a warning.
        for (tilt, own) in [(0.0, vec![]), (0.0005, vec![Level::Unchecked])] {
            let (mut j, name) = lost(vise);
            let to = Location { rot: quat_from_axis_angle(0, tilt), ..at(22.0, 0.0, 0.0) };
            let strap_name = clamp(&mut j, &strap(29.0), to);
            assert_eq!(level(&j.0, &name), [Level::Unchecked], "{vise} {tilt}: {:?}", seat_check::findings(&j.0));
            assert_eq!(level(&j.0, &strap_name), own, "{vise} {tilt}: {:?}", seat_check::findings(&j.0));
        }
    }
}

/// The same at a stock that is taken over (Z 0 to 27): the chuck stands 500 mm away.
#[test]
fn a_chuck_that_lost_a_stock_that_is_taken_over_excuses_no_clamp() {
    for (what, height, x, on, right) in [("over", 29.0, 22.0, false, Level::Hold), ("beside", 27.0, 82.0, false, Level::Unchecked), ("on a block", 27.0, 82.0, true, Level::Unchecked)] {
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        put(&world, &mut h, &Accessory::default_of("three_jaw_chuck").expect("chuck"), at(500.0, 0.0, 0.0));
        let name = put(&world, &mut h, &strap(height), at(x, 0.0, 0.0));
        if on {
            put(&world, &mut h, &block(height), at(x + 40.0, 0.0, 0.0));
        }
        assert_eq!(level(&world, &name), [right], "{what}: {:?}", seat_check::findings(&world));
    }
}

#[test]
fn an_empty_vise_is_spare_only_beside_a_clamp_that_presses() {
    // A hair over a touch, and a touch.
    for (off, right) in [(0.035, Level::Hold), (0.0, Level::Note)] {
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        put(&world, &mut h, &strap(27.0 + off), at(22.0, 0.0, 0.0));
        let vise = vise_at(&world, &mut h, 300.0, 26.86, 0.0);
        assert_eq!(level(&world, &vise), [right], "{off}: {:?}", seat_check::findings(&world));
    }
    // Only its heel block stands on the shelf at Z 10. The strap points away.
    let (world, mut h) = milled(10.0, None);
    put(&world, &mut h, &strap(27.0), Location { rot: quat_from_axis_angle(2, std::f64::consts::PI), ..at(197.5, 0.0, 10.0) });
    let vise = vise_at(&world, &mut h, 300.0, 26.86, 0.0);
    assert_eq!(level(&world, &vise), [Level::Hold], "{:?}", seat_check::findings(&world));
}

/// The shelf at Z 10 is round a boss with its walls at X 45 and Y 25 and its top at Z 18.
#[test]
fn a_wall_of_a_cut_stock_that_is_just_in_the_strap_holds_the_post() {
    for (height, words) in [(10.0, "8.000 mm in its strap"), (12.0, "6.000 mm in its strap")] {
        for deep in [0.05, 0.1, 0.2, 0.35] {
            let (world, mut h) = milled(10.0, None);
            let name = put(&world, &mut h, &strap(height), at(45.0 - deep, 0.0, 0.0));
            let found = of(&world, Level::Hold);
            assert!(found.len() == 1 && found[0].fixture == name && found[0].what.contains(words), "{height} {deep}: {found:?}");
        }
    }
    // The corner of the boss is 0.2 mm in the long side of a strap at 45 degrees.
    let (out, back) = (0.5 * 31.75 - 0.2, 30.3);
    let r = std::f64::consts::FRAC_1_SQRT_2;
    for (off, words) in [(0.0, Some("8.000 mm in its strap")), (0.4, None)] {
        let (world, mut h) = milled(10.0, None);
        let to = turned(45.0 + r * (out + off - back), 25.0 + r * (out + off + back), -45.0);
        put(&world, &mut h, &strap(10.0), to);
        let found = seat_check::findings(&world);
        let right = words.map_or(found.is_empty(), |w| found.len() == 1 && found[0].level == Level::Hold && found[0].what.contains(w));
        assert!(right, "corner {off}: {found:?}");
    }
}

#[test]
fn two_loose_clamps_do_not_excuse_each_other() {
    let mut j = own(true);
    stock(&mut j, slab(53.72, 31.0), 0.0);
    // Each strap is over the stud and the heel block of the other.
    for (y, deg) in [(0.0, 0.0), (10.0, -5.0)] {
        clamp(&mut j, &strap(33.0), turned(22.0, y, deg));
    }
    let all = holds(&j.0);
    assert!(all.len() == 2 && all.iter().all(|t| t.contains("2.000 mm over the stock")), "{all:?}");
}

/// Two steps of 15.5 mm along the strap of a clamp at `x`: the upper one is at Z 31.
fn steps_under(j: &mut Job, steps: u32, x: f64) -> String {
    clamp(j, &Accessory::StepBlock { steps, rise: 15.5, run: 15.0, width: 20.0 }, turned(x, 0.0, -90.0 * x.signum()))
}

/// A stock of 200 x 53.72 x 31 with a clamp at each end, 10 mm on it, and step blocks under
/// the first `blocks` straps. Then the stock gets `long` and `height`. The contour is clear
/// of the clamps. Also the names of the clamps and of the step blocks.
fn ends(blocks: usize, long: f64, height: f64) -> (Job, [String; 2], Vec<String>) {
    let mut j = own(true);
    let size = |dx: f64, dz: f64| StockShape::Box { dx, dy: 53.72, dz };
    stock(&mut j, size(200.0, 31.0), 0.0);
    let names = [(90.0, 0.0), (-90.0, 180.0)].map(|(x, deg)| clamp(&mut j, &strap(31.0), turned(x, 0.0, deg)));
    let under = [128.0, -128.0].iter().take(blocks).map(|x| steps_under(&mut j, 2, *x)).collect();
    stock(&mut j, size(long, height), 0.0);
    outline(&mut j, height);
    (j, names, under)
}

/// A contour round a part in the middle, from the top of the stock. The clearance is over
/// the clamps.
pub(super) fn outline(j: &mut Job, height: f64) {
    let mut cut = contour(height, 13.0);
    if let OpParams::Contour { clearance_z, .. } = &mut cut {
        *clearance_z = Height::fixed(100.0);
    }
    j.1.execute(&j.0, ImportModel::from_mesh("tall", cube(Point3::new(-28.0, -20.0, 4.0), Point3::new(28.0, 20.0, height))));
    op(&j.0, &mut j.1, "Outline", SrcRef::Entity("tall".into()), cut);
}

/// The stock gets 2 mm lower. A step block under a strap keeps the strap up, and nothing
/// holds the stock then.
#[test]
fn clamps_on_step_blocks_over_a_lower_stock_hold_the_post() {
    for blocks in [0, 2, 1] {
        for (height, held) in [(31.0, false), (29.0, true)] {
            let (j, names, under) = ends(blocks, 200.0, height);
            let found = seat_check::findings(&j.0);
            let posts = posting::post_setup_unwritten(&j.0);
            if !held {
                assert!(found.is_empty(), "{blocks} {height}: {found:?}");
                assert!(posts.is_ok(), "{blocks} {height}: {:?}", posts.err());
                continue;
            }
            assert!(posts.is_err(), "{blocks} {height}: it posts: {found:?}");
            assert_eq!(found.len(), 2, "{blocks}: {found:?}");
            for (i, name) in names.iter().enumerate() {
                let f = found.iter().find(|f| f.fixture == *name).expect("named");
                let text = f.text();
                assert!(f.level == Level::Hold && text.contains("2.000 mm over the stock"), "{blocks}: {text}");
                // A strap that a block keeps up does not come down with its height alone.
                let cure = under.get(i).map_or("set its clamp height to 29.000 mm".into(), |b| format!("take '{b}' away from under its strap"));
                assert!(text.contains(&cure) && text.contains("29.000 mm"), "{blocks}: {text}");
                assert_eq!(text.contains("it presses on '"), i < blocks, "{blocks}: {text}");
            }
        }
    }
}

/// Each clamp of `names` has one warning and no other finding is there. The first ones
/// name the block of `under` that they press on.
fn warned(world: &World, names: &[String], under: &[String], what: &str) {
    let found = seat_check::findings(world);
    assert_eq!(found.len(), names.len(), "{what}: {found:?}");
    for (i, name) in names.iter().enumerate() {
        let f = found.iter().find(|f| f.fixture == *name).unwrap_or_else(|| panic!("{what}: {name} is not named: {found:?}"));
        assert!(f.level == Level::Unchecked && f.what.contains("no stock is under its strap") && f.what.contains("Check what holds the stock"), "{what}: {f:?}");
        let on = under.get(i).map(|b| format!("It presses on '{b}'"));
        assert!(on.map_or(!f.what.contains("presses on '"), |on| f.what.contains(&on)), "{what}: {f:?}");
    }
}

/// The stock gets shorter, and each strap is 5 mm beside it. A step block under a strap
/// does not make the clamp silent when nothing holds the stock.
#[test]
fn clamps_on_step_blocks_beside_a_shorter_stock_are_named() {
    for height in [31.0, 29.0] {
        for blocks in [0, 1, 2] {
            let (j, names, under) = ends(blocks, 170.0, height);
            warned(&j.0, &names, &under, &format!("{blocks} {height}"));
            assert!(posting::post_setup_unwritten(&j.0).is_ok(), "{blocks} {height}");
        }
        // An imported fixture at the stock can hold it: the clamps can be there for the blocks.
        let (mut j, ..) = ends(2, 170.0, height);
        import(&mut j, "Riser", Point3::new(-20.0, -20.0, -20.0), Point3::new(20.0, 20.0, 0.0));
        let found = seat_check::findings(&j.0);
        assert!(found.is_empty(), "riser {height}: {found:?}");
    }
    // Setup1 milled the sides away, and the straps are 2 mm beside the part that is left.
    for blocks in [0, 2] {
        let (world, mut h) = milled(0.0, None);
        let names = [(47.0, 0.0), (-47.0, 180.0)].map(|(x, deg)| put(&world, &mut h, &strap(18.0), turned(x, 0.0, deg)));
        let step = Accessory::StepBlock { steps: 2, rise: 9.0, run: 15.0, width: 20.0 };
        let under: Vec<_> = [85.0_f64, -85.0].iter().take(blocks).map(|x| put(&world, &mut h, &step, turned(*x, 0.0, -90.0 * x.signum()))).collect();
        warned(&world, &names, &under, &format!("taken over, {blocks}"));
    }
    // A setup with no fixture at all has no finding and posts (decision point 4).
    let mut j = own(true);
    outline(&mut j, 29.0);
    assert!(seat_check::findings(&j.0).is_empty() && posting::post_setup_unwritten(&j.0).is_ok());
}

/// A clamp whose touch is not known does not make the hold of a loose one a warning.
#[test]
fn an_open_touch_does_not_excuse_a_loose_clamp() {
    let (world, mut h, top) = grid();
    let edge = put(&world, &mut h, &strap(29.0), at(125.0 - 0.1, 0.0, top - 29.0));
    let loose = put(&world, &mut h, &strap(29.0), Location { rot: quat_from_axis_angle(2, std::f64::consts::PI), ..at(-115.0, 0.0, top - 29.0 + 5.0) });
    assert_eq!((level(&world, &edge), level(&world, &loose)), (vec![Level::Unchecked], vec![Level::Hold]), "{:?}", seat_check::findings(&world));
}

#[test]
fn a_fixture_that_goes_through_the_strap_is_not_pressed_on() {
    // Steps along the strap at Z 15.5, 31 and 46.5: the strap is at Z 31, 2 mm over the stock.
    // Alone it is a hold; an imported riser at the stock makes a warning of it.
    for riser in [false, true] {
        for (steps, on) in [(2, true), (3, false)] {
            let mut j = own(true);
            if riser {
                import(&mut j, "Riser", Point3::new(-20.0, -20.0, -20.0), Point3::new(20.0, 20.0, 0.0));
            }
            clamp(&mut j, &strap(31.0), turned(22.0, 0.0, 0.0));
            let name = steps_under(&mut j, steps, 60.0);
            let (all, warned) = (holds(&j.0), said(&j.0));
            let (right, none) = if riser { (&warned, &all) } else { (&all, &warned) };
            assert!(none.is_empty() && right.len() == 1 && right[0].contains("2.000 mm over the stock"), "{riser} {steps}: {all:?} {warned:?}");
            assert_eq!(right[0].contains(&format!("presses on '{name}'")), on, "{riser} {steps}: {right:?}");
        }
    }
}

/// The side of the stock is known to a cell. Air in one reading and no stock in the other
/// both say that the strap does not press.
#[test]
fn a_clamp_over_the_edge_of_a_stock_from_a_grid_does_not_press() {
    for on in [0.1, 0.2, 0.5] {
        let (world, mut h, top) = grid();
        let name = put(&world, &mut h, &strap(29.0), at(125.0 - on, 0.0, top - 29.0 + 5.0));
        let found: Vec<_> = seat_check::findings(&world).into_iter().filter(|f| f.fixture == name).collect();
        assert!(found.len() == 1 && found[0].level == Level::Hold && found[0].what.contains("5.000 mm over"), "{on}: {found:?}");
    }
}

#[test]
fn a_stock_in_two_pieces_is_said_beside_a_clamp_alone() {
    let (world, mut h) = framed(None, 0);
    put(&world, &mut h, &strap(27.0), at(20.0, 0.0, 0.0));
    let said = of(&world, Level::Unchecked);
    assert!(said.len() == 1 && said[0].what.contains("in 2 pieces"), "{said:?}");
}

/// A strap that is narrower than two cells of the grid gets the answer of a wide one.
#[test]
fn a_narrow_strap_over_a_stock_from_a_grid_is_read() {
    let thin = strap(29.0).with_dim("stud_diameter", 0.2).and_then(|a| a.with_dim("strap_width", 0.4)).expect("thin");
    // In the middle, and half on the stock: its side at Y 26.86 is known to a cell only.
    let rows = [(0.0, 5.0, Level::Hold, "5.000 mm over"), (0.0, -10.0, Level::Hold, "10.000 mm in its strap"), (26.86, 5.0, Level::Hold, "5.000 mm over"), (26.86, 0.0, Level::Unchecked, "is not known")];
    for (y, gap, level, words) in rows {
        let (world, mut h, top) = grid();
        let name = put(&world, &mut h, &thin, at(115.0, y, top - 29.0 + gap));
        let found: Vec<_> = seat_check::findings(&world).into_iter().filter(|f| f.fixture == name).collect();
        assert!(found.len() == 1 && found[0].level == level && found[0].what.contains(words), "{y} {gap}: {found:?}");
    }
}

/// A strap that stands less than a cell outside the side of a stock from a grid can touch
/// it, or can stand in it. A wide and a narrow strap get the same answer, at a side of the
/// strap and at its toe. More than a cell outside, no stock is there. The strap presses on
/// a block and an imported fixture is at the stock: a known answer is quiet.
#[test]
fn a_strap_just_outside_a_stock_from_a_grid_is_not_known_at_each_width() {
    let thin = |h: f64| strap(h).with_dim("stud_diameter", 0.2).and_then(|a| a.with_dim("strap_width", 0.4)).expect("thin");
    // The gap is the height of the strap over the top of the stock.
    let rows = [(0.2, 0.0, true), (0.6, 0.0, true), (0.2, -10.0, true), (0.6, -10.0, true), (0.2, 5.0, false), (0.6, 5.0, false), (1.5, 0.0, false), (1.5, -10.0, false)];
    for (cells, gap, open) in rows {
        for toe in [true, false] {
            for (kind, half) in [(strap(29.0), 0.5 * 31.75), (thin(29.0), 0.2)] {
                let (world, mut h, top) = grid();
                let stock = held_stock::rough(&world, Some("Setup2")).expect("known").expect("taken over");
                let (max, off) = (stock.whole().expect("box").max, cells * stock.cell());
                super::import(&world, &mut h, "Riser", &[(Point3::new(-20.0, -20.0, top - 49.0), Point3::new(20.0, 20.0, top - 29.0))]);
                let (x, y) = if toe { (max.x + off, 0.0) } else { (max.x - 25.0, max.y + half + off) };
                let z = top - 29.0 + gap;
                let name = put(&world, &mut h, &kind, at(x, y, z));
                put(&world, &mut h, &block(29.0), at(x + 60.0, y, z));
                let found: Vec<_> = seat_check::findings(&world).into_iter().filter(|f| f.fixture == name).collect();
                let right = if open { found.len() == 1 && found[0].level == Level::Unchecked && found[0].what.contains("is not known") } else { found.is_empty() };
                assert!(right, "{cells} {gap} toe {toe} half {half}: {found:?}");
            }
        }
    }
}
