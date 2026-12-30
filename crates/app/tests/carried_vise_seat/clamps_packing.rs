//! #8387: packing between the strap of a clamp and the stock. Packing is a fixture that
//! goes in one piece from the top of the stock to the strap, on one line under the strap.
//! Such a clamp holds the stock, and a warning names the packing. The long stock is
//! 200 x 53.72 x 31; the pads are 6 mm.
//! Provenance: our own fixtures over plain clamping practice.

use super::clamps::{clamp, grid, turned};
use super::clamps_excuse::{level, lost, outline};
use super::own_stock::{Job, block as slab, own, stock};
use super::*;

const PI: f64 = std::f64::consts::PI;

fn long(j: &mut Job, height: f64) {
    stock(j, StockShape::Box { dx: 200.0, dy: 53.72, dz: height }, 0.0);
}

/// The long stock, a strap at Z 37 that is 10 mm over its end (its side is at `y`), and the
/// name of the clamp.
fn end(y: f64) -> (Job, String) {
    let mut j = own(true);
    long(&mut j, 31.0);
    let name = clamp(&mut j, &strap(37.0), turned(90.0, y, 0.0));
    (j, name)
}

/// The steps go along Y from `y`, the short one first.
fn upside_down(y: f64) -> Location {
    Location { rot: quat_from_axis_angle(1, PI), ..at(90.0, y, 37.0) }
}

/// The one finding on `clamp`: a hold with no `pad`. A warning on right packing names `pad`
/// and says nothing of taking it away.
fn judged(world: &World, clamp: &str, pad: Option<&str>, what: &str) {
    let all = seat_check::findings(world);
    let found: Vec<_> = all.iter().filter(|f| f.fixture == clamp).collect();
    assert_eq!(found.len(), 1, "{what}: {all:?}");
    let (level, text) = (found[0].level, found[0].text());
    let Some(pad) = pad else {
        assert!(level == Level::Hold && text.contains("mm over"), "{what}: {text}");
        return;
    };
    assert!(level == Level::Unchecked && text.contains(&format!("through '{pad}' only")), "{what}: {text}");
    for wrong in ["take '", "clamp height", "does not press", "not shown"] {
        assert!(!text.contains(wrong), "{what}: {text}");
    }
}

/// A clamp at each end of the long stock, each on a pad that lies on it. Then the stock
/// gets 2 mm lower, and the pads and the straps stay.
#[test]
fn packing_that_lies_on_the_stock_posts_with_a_warning() {
    for (height, right) in [(31.0, true), (29.0, false)] {
        let mut j = own(true);
        long(&mut j, 31.0);
        let names = [(90.0, 0.0), (-90.0, 180.0)].map(|(x, deg)| {
            let name = clamp(&mut j, &strap(37.0), turned(x, 0.0, deg));
            (name, clamp(&mut j, &block(6.0), at(x, 0.0, 31.0)))
        });
        long(&mut j, height);
        outline(&mut j, height);
        for (name, pad) in &names {
            judged(&j.0, name, right.then_some(pad), &format!("{height}"));
        }
        // The pads that the stock left are held too.
        let all = seat_check::findings(&j.0);
        let (count, each) = if right { (2, Level::Unchecked) } else { (4, Level::Hold) };
        assert!(all.len() == count && all.iter().all(|f| f.level == each), "{height}: {all:?}");
        let posts = posting::post_setup_unwritten(&j.0);
        assert_eq!(posts.is_ok(), right, "{height}: {:?}", posts.err());
    }
}

/// One clamp on packing holds the stock, as one that touches it does: the other one is a
/// warning when it is in the air, and quiet when it touches.
#[test]
fn a_clamp_on_packing_beside_a_loose_one() {
    for (height, own_level) in [(33.0, vec![Level::Unchecked]), (31.0, vec![])] {
        let (mut j, name) = end(0.0);
        let pad = clamp(&mut j, &block(6.0), at(90.0, 0.0, 31.0));
        let other = clamp(&mut j, &strap(height), turned(-90.0, 0.0, 180.0));
        outline(&mut j, 31.0);
        judged(&j.0, &name, Some(&pad), "packed");
        assert_eq!(level(&j.0, &other), own_level, "{height}: {:?}", seat_check::findings(&j.0));
        let gate = posting::verification_report(&j.0);
        assert_eq!(gate.warnings.iter().any(|w| w.message.contains("2.000 mm over")), height > 31.0, "{:?}", gate.warnings);
        assert!(posting::post_setup_unwritten(&j.0).is_ok(), "{height}");
    }
}

/// The pad lies on the stock and the strap presses on it. That is packing only where both
/// are on one line: 6 mm more to the side, the pad touches the stock beside the strap only.
#[test]
fn a_pad_that_touches_the_stock_outside_the_strap_is_no_packing() {
    let narrow = Accessory::Block { length: 30.0, width: 4.0, height: 6.0 };
    for (y, right) in [(8.0, false), (14.0, true)] {
        let (mut j, name) = end(26.86);
        let to = Location { rot: quat_from_axis_angle(2, 0.25 * PI), ..at(100.0, y, 31.0) };
        let pad = clamp(&mut j, &narrow, to);
        outline(&mut j, 31.0);
        let on = seat_check::findings(&j.0).iter().any(|f| f.fixture == name && f.what.contains(&format!("'{pad}'")));
        assert!(on, "the strap presses on the pad: {:?}", seat_check::findings(&j.0));
        judged(&j.0, &name, right.then_some(&pad), &format!("{y}"));
        assert_eq!(posting::post_setup_unwritten(&j.0).is_ok(), right, "{y}");
    }
}

/// A step block upside down has a leg of 6 mm and a step of 3 mm, 3 mm over the stock. The
/// side of the strap is at Y 15.875: the leg starts at Y 17, or at Y 9.
#[test]
fn a_leg_is_packing_only_under_the_strap() {
    for (y, right) in [(2.0, false), (-6.0, true)] {
        let (mut j, name) = end(0.0);
        let pad = clamp(&mut j, &Accessory::StepBlock { steps: 2, rise: 3.0, run: 15.0, width: 20.0 }, upside_down(y));
        let on = seat_check::findings(&j.0).iter().any(|f| f.fixture == name && f.what.contains(&format!("'{pad}'")));
        assert!(on, "the strap presses on the pad: {:?}", seat_check::findings(&j.0));
        judged(&j.0, &name, right.then_some(&pad), &format!("{y}"));
    }
}

/// The two bars of parallels on their side, one over the other with 2 mm of air between.
#[test]
fn two_pieces_with_air_between_are_no_packing() {
    let (mut j, name) = end(0.0);
    let bars = Accessory::Parallels { height: 20.0, thickness: 2.0, length: 20.0, spacing: 2.0 };
    let to = Location { rot: quat_from_axis_angle(0, 0.5 * PI), ..at(90.0, 10.0, 34.0) };
    let pad = clamp(&mut j, &bars, to);
    judged(&j.0, &name, None, "bars");
    assert!(seat_check::findings(&j.0).iter().any(|f| f.fixture == name && f.what.contains(&format!("presses on '{pad}'"))), "{:?}", seat_check::findings(&j.0));
}

/// The step lies on the stock and the leg stands 6 mm in it, both under the strap.
#[test]
fn packing_that_stands_in_the_stock_does_not_count() {
    let (mut j, name) = end(0.0);
    clamp(&mut j, &Accessory::StepBlock { steps: 2, rise: 6.0, run: 15.0, width: 20.0 }, upside_down(-6.0));
    judged(&j.0, &name, None, "a leg in the stock");
}

/// A block that stands on the table beside the stock is under the strap too. Each fixture
/// is read, in each order.
#[test]
fn packing_is_found_beside_a_block_that_stands_on_the_table() {
    for first in [true, false] {
        let (mut j, name) = end(0.0);
        let mut pad = String::new();
        for tall in [first, !first] {
            if tall {
                clamp(&mut j, &block(37.0), at(125.0, 0.0, 0.0));
            } else {
                pad = clamp(&mut j, &block(6.0), at(90.0, 0.0, 31.0));
            }
        }
        judged(&j.0, &name, Some(&pad), &format!("tall first {first}"));
    }
}

/// A stock that is taken over: read exactly, and read from a grid. There the side of the
/// stock is known to a cell, and a pad that is 0.1 mm on it does not count.
#[test]
fn packing_on_a_stock_that_is_taken_over() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let name = put(&world, &mut h, &strap(33.0), at(22.0, 0.0, 0.0));
    let pad = put(&world, &mut h, &block(6.0), at(20.0, 0.0, 27.0));
    judged(&world, &name, Some(&pad), "exact");
    // The second line of the strap is at X 124.95, and the stock ends at X 125.
    let toe = 124.95 - 0.02 - (152.4 - 31.75 - 0.04) / 32.0;
    for (x, right) in [(115.0, true), (134.9, false)] {
        let (world, mut h, top) = grid();
        let name = put(&world, &mut h, &strap(29.0), at(if right { 110.0 } else { toe }, 0.0, top + 6.0 - 29.0));
        let pad = put(&world, &mut h, &block(6.0), at(x, 0.0, top));
        judged(&world, &name, right.then_some(&pad), &format!("grid {x}"));
    }
}

/// A clamp on packing excuses no lost vise: that needs a strap on the stock.
#[test]
fn a_clamp_on_packing_excuses_no_lost_vise() {
    let (mut j, vise) = lost(true);
    stock(&mut j, slab(53.72, 29.0), 0.0);
    let name = clamp(&mut j, &strap(35.0), turned(22.0, 0.0, 0.0));
    let pad = clamp(&mut j, &block(6.0), at(20.0, 0.0, 29.0));
    judged(&j.0, &name, Some(&pad), "packed");
    assert_eq!(level(&j.0, &vise), [Level::Hold], "{:?}", seat_check::findings(&j.0));
}
