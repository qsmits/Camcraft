//! #9281: a rapid at a copy of a pattern folder. The path is judged one time, so a rapid straight down, and the cutter on a
//! lateral one, are clear only when they are clear of the stock at each enabled copy.
//! Provenance: our own synthetic fixtures.

use camcraft_app::commands::{CreatePatternFolder, SetPatternInstanceEnabled};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::{PatternKind, PatternOrder};

use super::*;

/// The block of 100 x 40 x 30, in Setup1 or carried into Setup2.
fn block_in(setup: &str) -> Doc {
    let mut d = Doc::new(30.0, None);
    d.activate(setup);
    let w = &d.world;
    let short = Tool { flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 20.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    let long = Tool { flute_len: 60.0, ..short.clone() };
    let tap = Tool { flute_len: 60.0, ..catalog_tool("TAP-M6") };
    for (name, tool) in [("Drill", short), ("LongDrill", long), ("Tap", tap)] {
        d.history.execute(w, AddTool::new(w, name, tool).expect("tool"));
    }
    d
}

/// Two holes at X `x` left and right, at Y `y`. The R plane is at Z12.
fn holes(x: f64, y: f64, hop: f64) -> OpParams {
    let mut p = drill(y, hop, 3.0);
    if let OpParams::Drill { holes, .. } = &mut p {
        holes.iter_mut().zip([-x, x]).for_each(|(h, x)| h.xy.x = x);
    }
    p
}

/// A slot along X from Z30 to Z10, `width` wide about Y `y`.
fn slot(y: f64, width: f64) -> OpParams {
    let mut p = super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width: w, .. } = &mut p {
        (*a, *b, *w) = (Point2::new(-45.0, y), Point2::new(45.0, y), width);
    }
    p
}

const BACK: [f64; 3] = [0.0, -1.0, 0.0];

fn put_in_folder(d: &mut Doc, members: &[&str], (dir, count, spacing): ([f64; 3], u32, f64), order: PatternOrder, off: &[u32]) {
    let w = &d.world;
    let names: Vec<String> = members.iter().map(|m| (*m).to_owned()).collect();
    d.history.execute(w, CreatePatternFolder::new(w, &PatternKind::Linear { dir, count, spacing }, order, &names).expect("folder"));
    let key = folder_of_member(w, members[0]).expect("a folder").0;
    for n in off {
        d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, *n, false).expect("copy"));
    }
    members.iter().for_each(|m| d.generate(m));
}

fn places_of(d: &Doc, op: &str) -> Option<Vec<u32>> {
    folder_of_member(&d.world, op).map(|(_, f)| f.disabled_instances.clone())
}

/// What holds the post: the rapids of `op` that are named for the cutter, and for the shank or the holder.
fn named(d: &Doc, op: &str) -> (usize, usize) {
    println!("DBG {:?} {:?}", places_of(d, op), model::toolpath_of(&d.world, &model::find_by_name(&d.world, op).expect("op")).map(|t| (t.warnings, t.path.notes, t.path.moves.iter().take(5).map(|m| (m.kind, m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z)).collect::<Vec<_>>())));
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, op).expect("op")).expect("path");
    let cutter = tp.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).count();
    let stack = tp.warnings.iter().filter(|w| matches!(w, Warning::ShankHit { .. })).count();
    let posted = posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}"));
    assert_eq!(cutter + stack > 0, posted.is_err(), "{:?} {posted:?}", tp.warnings);
    assert_eq!(cutter + stack > 0, tp.path.notes.iter().any(|n| n.starts_with("copy 2 of the pattern folder")), "{:?} {:?}", tp.warnings, tp.path.notes);
    (cutter, stack)
}

fn one(setup: &str, tool: &str, op: OpParams, by: ([f64; 3], u32, f64), off: &[u32]) -> (usize, usize) {
    let mut d = block_in(setup);
    d.add("Op", tool, SrcRef::Stock, op);
    put_in_folder(&mut d, &["Op"], by, PatternOrder::ByTool, off);
    named(&d, "Op")
}

/// The job of the issue: the holes of copy 1 are in front of the block, and those of copy 2 in the middle of it.
#[test]
fn a_drill_that_goes_down_into_the_block_at_a_copy_is_held() {
    for setup in ["Setup1", "Setup2"] {
        let at = |x: f64, y: f64, off: &[u32]| one(setup, "Drill", holes(x, y, 31.0), (BACK, 2, 30.0), off);
        assert_eq!(at(30.0, 31.0, &[]), (2, 0), "{setup}: both copies on");
        assert_eq!(at(30.0, 31.0, &[1]), (2, 0), "{setup}: only copy 2 on");
        assert_eq!(at(30.0, 31.0, &[2]), (0, 0), "{setup}: only copy 1 on");
        assert_eq!(at(30.0, 54.0, &[]), (0, 2), "{setup}: only the holder is over the block, 6 mm");
        assert_eq!(at(30.0, 61.0, &[]), (0, 0), "{setup}: copy 2 is 1 mm in front of the block");
    }
}

/// The holes of copy 2 are beside the two ends of the block, and the way from one to the other goes through it at Z12.
#[test]
fn a_cutter_that_hops_through_the_block_at_a_copy_is_held() {
    let at = |y: f64, hop: f64| one("Setup1", "LongDrill", holes(62.0, y, hop), (BACK, 2, 30.0), &[]);
    assert_eq!(at(31.0, 12.0), (1, 0), "the hop goes through the block");
    assert_eq!(at(31.0, 31.0), (0, 0), "the hop goes over it");
    assert_eq!(at(54.0, 12.0), (0, 0), "the hop goes along the front, 1 mm clear");
}

/// A mill and a tap: the law reads the path and not the kind.
#[test]
fn a_mill_and_a_tap_are_read_as_a_drill() {
    for off in [&[][..], &[1]] {
        let (cutter, _) = one("Setup1", "Short", disc_at(0.0, 40.0), (BACK, 2, 40.0), off);
        assert!(cutter > 0, "the mill goes down in the block at copy 2, off {off:?}");
        let mut tap = holes(30.0, 31.0, 31.0);
        if let OpParams::Drill { cycle, .. } = &mut tap {
            *cycle = CycleChoice::Tap;
        }
        assert_eq!(one("Setup1", "Tap", tap, (BACK, 2, 30.0), off), (2, 0), "the tap, off {off:?}");
    }
    assert_eq!(one("Setup1", "Short", disc_at(0.0, 40.0), ([1.0, 0.0, 0.0], 2, 30.0), &[]), (0, 0), "both copies in front of the block");
}

/// Copy 2 stands where a slot took the block down: in a folder with the drill, by itself at that place, and as a copy of its own
/// folder. A slot that is narrower than the holder leaves stock for it, and one at the place of copy 1 cuts nothing at copy 2.
#[test]
fn a_copy_where_the_stock_is_cut_down_ahead_posts() {
    for order in [PatternOrder::ByTool, PatternOrder::ByPart] {
        for (width, held) in [(26.0, false), (15.0, true)] {
            let mut d = block_in("Setup1");
            d.add("Slot", "Mill", SrcRef::Stock, slot(31.0, width));
            d.add("Op", "Drill", SrcRef::Stock, holes(30.0, 31.0, 31.0));
            put_in_folder(&mut d, &["Slot", "Op"], (BACK, 2, 30.0), order, &[]);
            assert_eq!(named(&d, "Op").1 > 0, held, "in one folder, {order:?}, {width} wide");
        }
    }
    for (y, width, folder, held) in [(1.0, 26.0, false, false), (1.0, 15.0, false, true), (31.0, 26.0, false, true), (61.0, 26.0, true, false)] {
        let mut d = block_in("Setup1");
        d.add("Slot", "Mill", SrcRef::Stock, slot(y, width));
        if folder {
            put_in_folder(&mut d, &["Slot"], (BACK, 2, 60.0), PatternOrder::ByTool, &[]);
        }
        d.add("Op", "Drill", SrcRef::Stock, holes(30.0, 31.0, 31.0));
        put_in_folder(&mut d, &["Op"], (BACK, 2, 30.0), PatternOrder::ByTool, &[]);
        assert_eq!(named(&d, "Op") != (0, 0), held, "the slot at Y{y}, {width} wide, folder {folder}");
    }
}

/// The copies, and the places of the cuts ahead, are in the stamp: a path from before is out of date and the post holds it.
#[test]
fn a_folder_that_is_made_after_generate_makes_the_path_stale() {
    let mut d = block_in("Setup1");
    d.add("Slot", "Mill", SrcRef::Stock, slot(61.0, 26.0));
    d.add("Op", "Drill", SrcRef::Stock, holes(30.0, 31.0, 31.0));
    assert!(d.fresh("Op"));
    let row = |spacing: f64| PatternKind::Linear { dir: BACK, count: 2, spacing };
    let w = &d.world;
    d.history.execute(w, CreatePatternFolder::new(w, &row(30.0), PatternOrder::ByTool, &["Op".to_owned()]).expect("folder"));
    assert!(!d.fresh("Op"), "the copies are not judged yet");
    assert!(posting::post_setup_unwritten(&d.world).is_err(), "the old path is held");
    d.generate("Op");
    assert!(d.fresh("Op") && named(&d, "Op") == (2, 0), "judged at copy 2, where nothing is cut ahead");
    let w = &d.world;
    d.history.execute(w, CreatePatternFolder::new(w, &row(60.0), PatternOrder::ByTool, &["Slot".to_owned()]).expect("folder"));
    d.generate("Slot");
    assert!(!d.fresh("Op"), "the slot has a copy at copy 2 now");
    d.generate("Op");
    assert_eq!(named(&d, "Op"), (0, 0), "copy 2 is cut down");
    let key = folder_of_member(&d.world, "Slot").expect("a folder").0;
    let w = &d.world;
    d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, 2, false).expect("copy"));
    assert!(!d.fresh("Op"), "and now it has none");
}
