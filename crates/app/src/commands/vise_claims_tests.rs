//! What nobody can say is not said, and what CamCraft did not place is not touched.
//! Provenance: our own tests.

use super::*;

/// Parallels beside the end of the stock carry nothing: no word on them.
#[test]
fn no_good_word_on_parallels_beside_the_stock() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.raise(&v, 5.0);
    assert!(j.fact(&v).sound().is_some());
    let bars = j.bars().remove(0);
    let z = j.pos(&bars)[2];
    j.place(&bars, at(130.0, 0.0, z));
    assert!(j.fact(&v).sound().is_none(), "{:?}", j.fact(&v));
}

/// A small block that was imported over the vise has no jaws.
#[test]
fn no_good_word_on_an_imported_shape() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.h.execute(&j.w, UpdateModel::new(&j.w, &v, cube(Point3::new(-5.0, -35.0, -60.0), Point3::new(5.0, -25.0, -50.0))).expect("imported"));
    assert!(j.fact(&v).sound().is_none(), "{:?}", j.fact(&v));
}

/// A block along X with the profile `ring` (Y, Z), which `tris` fill.
fn along_x(ring: &[(f64, f64)], tris: &[(usize, usize, usize)]) -> Mesh {
    let mut t = Vec::new();
    let mut add = |a, b, c| t.push(crate::geometry::Triangle::new(a, b, c));
    let at = |x: f64, i: usize| Point3::new(x, ring[i].0, ring[i].1);
    for i in 0..ring.len() {
        let k = (i + 1) % ring.len();
        add(at(-50.0, i), at(50.0, k), at(50.0, i));
        add(at(-50.0, i), at(-50.0, k), at(50.0, k));
    }
    for &(a, b, c) in tris {
        add(at(50.0, a), at(50.0, b), at(50.0, c));
        add(at(-50.0, a), at(-50.0, c), at(-50.0, b));
    }
    Mesh::from_facets(t)
}

/// A stock with a rib 40 wide that stands 2 mm out of its underside: the rib is the lowest
/// place between the jaws, and the steps of the jaws carry nothing.
#[test]
fn no_good_word_on_a_stock_that_is_no_box() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let ring = [(-20.0, 0.0), (20.0, 0.0), (20.0, 2.0), (30.0, 2.0), (30.0, 30.0), (-30.0, 30.0), (-30.0, 2.0), (-20.0, 2.0)];
    let tee = along_x(&ring, &[(0, 1, 2), (0, 2, 7), (6, 7, 2), (6, 2, 3), (6, 3, 4), (6, 4, 5)]);
    j.h.execute(&j.w, ImportModel::from_mesh("tee", tee));
    j.h.execute(&j.w, SetStock::new(&j.w, StockShape::FromModel { source: "tee".into() }, Location::default()).expect("a stock"));
    let v = j.vise(&grip_step(3.0), VisePlacement::FitStock);
    assert!(j.fact(&v).sound().is_none(), "{:?}", j.fact(&v));
}

/// Typed and typed back: the numbers are those of CamCraft, the will is the user's. Only
/// an undo of all of it, or a new placement by CamCraft, makes the vise follow again.
#[test]
fn a_type_and_type_back_does_not_revive_the_following() {
    type Step = fn(&mut Job, &str, bool);
    let opening: Step = |j, v, back| j.h.execute(&j.w, SetVise::opening(&j.w, v, if back { 60.0 } else { 66.0 }).expect("opens"));
    let turn: Step = |j, v, back| j.h.execute(&j.w, TurnFixture::new(&j.w, v, 2, if back { -90.0 } else { 90.0 }).expect("turns"));
    let place: Step = |j, v, back| j.place(v, at(if back { 0.0 } else { 4.0 }, 0.0, 0.0));
    for (name, step) in [("opening", opening), ("turn", turn), ("place", place)] {
        let mut j = Job::new(Some("Setup1"), (60.0, 60.0));
        let v = j.vise(&grip_step(3.0), VisePlacement::FitStock);
        step(&mut j, &v, false);
        step(&mut j, &v, true);
        assert!(j.follow(70.0, 70.0).moved.is_empty(), "{name}");
        assert!((j.open(&v) - 60.0).abs() < 1e-9, "{name}");
        for _ in 0..3 {
            assert!(j.h.undo(&j.w));
        }
        assert_eq!(j.follow(70.0, 70.0).moved, std::slice::from_ref(&v), "{name}: undone");
    }
    // The parallels that CamCraft put in it, moved and moved back.
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.raise(&v, 5.0);
    let bars = j.bars().remove(0);
    let z = j.pos(&bars)[2];
    j.place(&bars, at(0.0, 5.0, z));
    j.place(&bars, at(0.0, 0.0, z));
    assert!(j.follow(100.0, 70.0).moved.is_empty());
}

fn pair(j: &mut Job, to: Location, spacing: f64) -> String {
    let bars = Accessory::Parallels { height: 15.0, thickness: 3.0, length: 150.0, spacing };
    let cmd = InsertAccessory::new(&j.w, &bars, j.setup, AccessoryPlacement::At(to)).expect("bars");
    let name = cmd.name().to_owned();
    j.h.execute(&j.w, cmd);
    name
}

/// Spare bars 10 mm over the stock, and bars under it that a second vise has too: no step
/// takes them away.
#[test]
fn bars_of_the_user_are_never_taken_out() {
    let high = |j: &Job| SetStock::new(&j.w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 50.0 }, Location::default()).expect("a stock");
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let set = high(&j);
    j.h.execute(&j.w, set);
    let p = listed("125 mm").with_opening(60.0);
    let v = j.vise(&p, VisePlacement::At(at(0.0, 30.0, -5.0)));
    let spare = pair(&mut j, at(0.0, 0.0, 60.0), 54.0);
    for above in [10.0, 50.0 - p.jaw_height] {
        let was = j.file();
        let step = RaiseInVise::new(&j.w, j.setup, &v, above);
        assert!(step.as_ref().err().is_some_and(|e| e.to_string().contains(&spare)), "{above}: {:?}", step.err().map(|e| e.to_string()));
        assert!(j.file() == was && j.bars() == [spare.clone()]);
    }

    let mut j = Job::new(Some("Setup1"), (400.0, 60.0));
    let (a, _) = (j.vise(&p, VisePlacement::At(at(-80.0, 30.0, -15.0))), j.vise(&p, VisePlacement::At(at(80.0, 30.0, -15.0))));
    let under = pair(&mut j, at(0.0, 0.0, -15.0), 54.0);
    let step = RaiseInVise::new(&j.w, j.setup, &a, 30.0 - p.jaw_height);
    assert!(step.err().is_some_and(|e| e.to_string().contains(&under)));
}

/// The undo of a pair that was taken out gives the very same file back.
#[test]
fn an_undo_gives_the_same_pair_back() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.raise(&v, 5.0);
    j.raise(&v, 6.0);
    let was = j.file();
    j.raise(&v, 30.0 - listed("125 mm").jaw_height);
    assert!(j.bars().is_empty() && j.h.undo(&j.w));
    assert_eq!(j.file(), was);
}
