//! #9452: a project that was saved before #9422 keeps its pair half the jaw opening
//! off the middle. The post is held, with the vise, the pair, the distance and the way
//! out in the text; a new fit takes the hold away. A pair that somebody placed by hand
//! where it carries the part gives no finding.
//! Provenance: our own fixtures over plain vise practice.

use super::*;
use camcraft_app::commands::{CreateSetup, MoveFixture, SeatFixture, SetAccessory};
use camcraft_app::seat_check::{self, Level};
use camcraft_app::vise::ViseStyle;

/// The job with the pair of 5 mm where the fit of before put it, saved and opened. In
/// `setup`, or in a document that names none.
fn saved(size: &str, turn: f64, setup: bool) -> (Job, String) {
    let mut j = job(size, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStockTurned(turn));
    if setup {
        j.h.execute(&j.world, CreateSetup::new(&j.world, Some("Setup1"), None).expect("a setup"));
    }
    let pair = j.fitted(5.0);
    let old = old_place(&j);
    j.h.execute(&j.world, MoveFixture::new(&j.world, &pair, old).expect("as it was saved"));
    let text = project::save_text(&j.world).expect("save");
    let world = new_world();
    project::open(&world, &text).expect("open");
    let j = Job { world, h: History::default(), vise: j.vise };
    assert_eq!(j.pose(&pair), old, "an open moves nothing");
    (j, pair)
}

fn holds(j: &Job) -> Vec<String> {
    seat_check::findings(&j.world).iter().filter(|f| f.level == Level::Hold).map(|f| f.text()).collect()
}

#[test]
fn a_saved_pair_off_the_middle_holds_the_post_until_it_is_fitted_again() {
    for (turn, setup) in TURNS.into_iter().flat_map(|t| [(t, false), (t, true)]) {
        let (mut j, pair) = saved(CENTRED, turn, setup);
        let what = format!("turned {turn}, a setup {setup}");
        // Half the opening: 22 mm of 44, or 30 of 60.
        let off = if turn % 180.0 == 0.0 { "22.000 mm" } else { "30.000 mm" };
        let found = holds(&j);
        assert_eq!(found.len(), 1, "{what}: one word for one cause: {found:?}");
        for words in [pair.as_str(), &format!("'{}'", j.vise), off, "fit them in the vise again"] {
            assert!(found[0].contains(words), "{what}: {words}: {}", found[0]);
        }
        assert_eq!(found[0].contains("setup 'Setup1'"), setup, "{what}: {}", found[0]);
        // Hole B of #9422, 15.5 mm from the middle: it goes into the real parallel.
        let into = if turn % 180.0 == 0.0 { 15.5 } else { 23.5 };
        let why = j.through_hole((0.0, 0.0), into).expect_err("held");
        assert!(why.contains(off), "{what}: {why}");
        let vise = j.pose(&j.vise);
        j.h.execute(&j.world, SeatFixture::new(&j.world, &pair).expect("fits again"));
        assert_eq!((holds(&j), j.pose(&j.vise)), (Vec::new(), vise), "{what}: the pair moved, not the vise");
        let (jaws, got) = (j.jaw_faces((0.0, 0.0)), j.faces(&pair));
        assert!(got.iter().zip(bars(jaws, 5.0)).all(|(g, w)| (g - w).abs() < 1e-3), "{what}: {got:?} {jaws:?}");
        let why = posting::post_setup_unwritten(&j.world).map(|_| ()).expect_err("the hole is in the pair").to_string();
        assert!(why.contains("strikes a fixture") && why.contains(&pair), "{what}: read at the right place now: {why}");
        assert!(j.h.undo(&j.world) && holds(&j).len() == 1, "{what}: one undo step");
    }
}

#[test]
fn after_a_new_fit_the_clear_hole_posts() {
    for setup in [false, true] {
        let (mut j, pair) = saved(CENTRED, 0.0, setup);
        let why = j.through_hole((0.0, 0.0), 0.0).expect_err("held");
        assert!(why.contains("22.000 mm"), "{why}");
        j.h.execute(&j.world, SeatFixture::new(&j.world, &pair).expect("fits again"));
        let program = posting::post_setup_unwritten(&j.world).expect("posts").program;
        assert!(program.contains("M30"));
    }
}

/// Placed by hand: against the jaws, or both bars under the stock with a smaller gap.
/// What does not carry the stock there is held: too low, with a bar beside it, or with a
/// bar in the jaw.
#[test]
fn a_pair_by_hand_that_carries_the_part_gives_no_finding() {
    for (size, turn, setup) in [FIXED, CENTRED].into_iter().flat_map(|s| TURNS.map(|t| (s, t, t < 100.0))) {
        let mut j = job(size, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStockTurned(turn));
        if setup {
            j.h.execute(&j.world, CreateSetup::new(&j.world, Some("Setup1"), None).expect("a setup"));
        }
        let pair = j.fitted(5.0);
        let (at, what) = (j.pose(&pair), format!("{size} at {turn}, a setup {setup}"));
        assert!(holds(&j).is_empty(), "{what}, fitted: {:?}", holds(&j));
        let sizes = |j: &Job| fixture::def_of(&j.world, &model::find_by_name(&j.world, &pair).expect("pair")).and_then(|d| d.accessory).expect("sizes");
        let narrow = sizes(&j).with_dim("spacing", 12.0).expect("a gap");
        j.h.execute(&j.world, SetAccessory::new(&j.world, &pair, narrow).expect("narrow"));
        let half = if turn % 180.0 == 0.0 { 22.0 } else { 30.0 };
        // By hand 4 mm to one side: both bars are under the stock still.
        for (side, down, good) in [(0.0, 0.0, true), (4.0, 0.0, true), (-4.0, 0.0, true), (0.0, 1.0, false), (24.0, 0.0, false), (half - 8.0, 0.0, false)] {
            let d = quat_rotate_point(at.rot, Point3::new(0.0, side, 0.0));
            let to = Location { pos: Point3::new(at.pos.x + d.x, at.pos.y + d.y, at.pos.z - down), rot: at.rot };
            j.h.execute(&j.world, MoveFixture::new(&j.world, &pair, to).expect("by hand"));
            let found = holds(&j);
            assert_eq!(found.is_empty(), good, "{what}, {side} to the side, {down} down: {found:?}");
        }
    }
}

/// A second pair that lies lower under the part, and a pair beside a block that carries
/// the part, are not judged: the part lies on the other one.
#[test]
fn one_that_carries_is_enough() {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let pair = j.fitted(5.0);
    let at = j.pose(&pair);
    let low = Accessory::default_of("parallels").and_then(|a| a.with_dim("height", 1.0).ok()).and_then(|a| a.with_dim("spacing", 10.0).ok()).expect("a low pair");
    let cmd = InsertAccessory::new(&j.world, &low, None, AccessoryPlacement::At(at)).expect("a second pair");
    let second = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    assert!(holds(&j).is_empty(), "{:?}", holds(&j));
    j.h.execute(&j.world, DeleteFixture::new(&j.world, &pair).expect("gone"));
    assert!(holds(&j).len() == 1 && holds(&j)[0].contains(&second), "alone it does not carry: {:?}", holds(&j));
    let block = Accessory::Block { length: 40.0, width: 6.0, height: -at.pos.z };
    j.h.execute(&j.world, InsertAccessory::new(&j.world, &block, None, AccessoryPlacement::At(at)).expect("a block"));
    assert!(holds(&j).is_empty(), "a block with its top at the stock: {:?}", holds(&j));
}

/// A fixed jaw, a grip step with no pair, a pair that is not in a vise, and no stock
/// between the jaws: nothing new is said.
#[test]
fn other_vises_and_pairs_get_no_finding() {
    for turn in TURNS {
        for setup in [false, true] {
            let (j, _) = saved(FIXED, turn, setup);
            assert!(seat_check::findings(&j.world).is_empty(), "a fixed jaw at {turn}: {:?}", seat_check::findings(&j.world));
        }
        let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStockTurned(turn));
        j.h.execute(&j.world, DeleteFixture::new(&j.world, &j.vise).expect("gone"));
        let mut p = vise::size(CENTRED).expect(CENTRED).half_open();
        if let ViseStyle::SelfCentering(sc) = &mut p.style {
            (sc.lip_height, sc.lip_depth, sc.grip_depth, sc.grip_width) = (0.0, 0.0, 3.0, 1.5);
        }
        j.h.execute(&j.world, InsertVise::new(&j.world, &p, None, VisePlacement::FitStockTurned(turn)).expect("a grip step"));
        assert!(seat_check::findings(&j.world).is_empty(), "a grip step at {turn}");
    }
    // The pair on the table beside the vise, and one in a vise that holds nothing.
    let par = Accessory::default_of("parallels").expect("kind");
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let spare = vise::size(CENTRED).expect(CENTRED).half_open();
    let far = |y: f64| Location { pos: Point3::new(900.0, y, 0.0), ..Default::default() };
    j.h.execute(&j.world, InsertVise::new(&j.world, &spare, None, VisePlacement::At(far(0.0))).expect("a spare vise"));
    for y in [20.0, 900.0] {
        j.h.execute(&j.world, InsertAccessory::new(&j.world, &par, None, AccessoryPlacement::At(far(y))).expect("a pair"));
    }
    assert!(seat_check::findings(&j.world).is_empty(), "{:?}", seat_check::findings(&j.world));
}
