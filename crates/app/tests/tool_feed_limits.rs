//! The feeds that a tool gives to an operation, at their limits: a machine
//! that is slower than the tool, a cut that can drive Z, and a tool that
//! states no feed.
//!
//! Gate map: covers app::operation (feed_hold, seed_for_tool, tool_seed,
//! origins), app::tool_change.
//! Provenance: our own tests over our own commands.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationLinks, EditOperationParams, History, LoadMachine, SetStock, SetStockMaterial};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::operation::origins::{Number, Origin};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, feed_hold, seed_for_tool, seed_params};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::model;
use flecs_ecs::prelude::World;

const STEEL: Option<WorkMaterial> = Some(WorkMaterial::MildSteel);

fn mill(feed: f64, rows: &[CuttingRow]) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog tool");
    Tool { feed, cutting: rows.to_vec(), ..base }
}

/// A mill whose X and Y take 2000 mm/min and whose Z takes 400.
fn doc(tools: &[(&str, Tool)]) -> (World, History) {
    doc_at(tools, None)
}

/// The same with a spindle maximum.
fn doc_at(tools: &[(&str, Tool)], spindle_max: Option<f64>) -> (World, History) {
    let (w, mut h) = (new_world(), History::default());
    let axis = |name: &str, feed: f64| AxisLimits { name: name.into(), feed: Some(feed), ..Default::default() };
    let axes = vec![axis("X", 2000.0), axis("Y", 2000.0), axis("Z", 400.0)];
    let m = Machine { model: "M".into(), kind: Some("mill".into()), spindle_max, axes, ..Default::default() };
    h.execute(&w, LoadMachine::new(&w, "m.mch".into(), Some(m)).expect("machine"));
    for (n, t) in tools {
        h.execute(&w, AddTool::new(&w, n, t.clone()).expect("tool"));
    }
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    (w, h)
}

fn seeded(w: &World, kind: &str, tool: &Tool) -> OpParams {
    let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
    seed_for_tool(w, &mut p, tool);
    p
}

fn op(w: &World) -> Operation {
    model::find_by_name(w, "Op").and_then(|e| model::operation_of(w, &e)).expect("op")
}

/// The words of the operation page on the held feeds.
fn words(w: &World) -> Option<String> {
    let op = op(w);
    let tool = model::find_by_name(w, &op.tool).and_then(|e| model::tool_of(w, &e)).expect("tool");
    feed_hold::words(w, &op, &tool)
}

fn add(w: &World, h: &mut History, kind: &str, name: &str, tool: &Tool) {
    h.execute(w, CreateOperation::new(w, "Op", name, SrcRef::Stock, seeded(w, kind, tool)).expect("op"));
}

fn type_feed(w: &World, h: &mut History, v: f64) {
    let mut p = op(w).params;
    if let OpParams::Pocket { feed, .. } = &mut p {
        *feed = v;
    }
    h.execute(w, EditOperationParams::new(w, "Op", p).expect("typed"));
}

fn pocket(w: &World) -> (f64, f64) {
    let op = op(w);
    let OpParams::Pocket { feed, plunge_feed, .. } = op.params else { panic!("a pocket") };
    (feed, plunge_feed)
}

#[test]
fn a_new_operation_never_starts_over_the_feed_of_its_machine() {
    let t = mill(3000.0, &[]);
    let (w, _h) = doc(&[("T", t.clone())]);
    let OpParams::Pocket { feed, plunge_feed, .. } = seeded(&w, "2D Pocket", &t) else { panic!("a pocket") };
    assert_eq!((feed, plunge_feed), (2000.0, 400.0), "the tool has F3000 and plunge 750");
    // A finish on a wall can drive Z at the whole feed (#6981).
    let OpParams::Finish3D { feed, .. } = seeded(&w, "3D Finish", &t) else { panic!("a finish") };
    assert_eq!(feed, 400.0);
    // Without a limit of the machine under it, the tool's own.
    let slow = mill(900.0, &[]);
    let OpParams::Pocket { feed, plunge_feed, .. } = seeded(&w, "2D Pocket", &slow) else { panic!("a pocket") };
    assert_eq!((feed, plunge_feed), (900.0, 225.0));
}

/// A hole cycle feeds down: Z holds it, not X and Y.
#[test]
fn a_drill_is_held_to_the_feed_of_z() {
    let t = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog tool");
    assert!(t.feed > 400.0 && t.feed < 2000.0, "else this proves nothing: {}", t.feed);
    let (w, _h) = doc(&[("D", t.clone())]);
    let OpParams::Drill { feed, plunge_feed, .. } = seeded(&w, "Drill", &t) else { panic!("a drill") };
    assert_eq!((feed, plunge_feed), (400.0, 400.0));
}

#[test]
fn a_tool_without_a_feed_leaves_the_start_values() {
    for feed in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let t = mill(feed, &[]);
        let w = new_world();
        let p = seeded(&w, "2D Pocket", &t);
        let OpParams::Pocket { feed: f, plunge_feed, .. } = p else { panic!("a pocket") };
        assert_eq!((f, plunge_feed), (1200.0, 300.0), "a tool feed of {feed}");
    }
}

/// The material and the tool move a held number as each other given one, and
/// what they give is held too. A number over the limit lands as it was typed: the
/// post refuses that one with the axis and both numbers. The next change holds it.
#[test]
fn a_held_feed_still_follows_and_a_typed_one_is_held_at_the_next_change() {
    let t = mill(3000.0, &[CuttingRow::plain(STEEL, 9000.0, 2600.0)]);
    let slow = mill(900.0, &[]);
    let (w, mut h) = doc(&[("T", t.clone()), ("SLOW", slow)]);
    h.execute(&w, CreateOperation::new(&w, "Op", "T", SrcRef::Stock, seeded(&w, "2D Pocket", &t)).expect("op"));
    assert_eq!(pocket(&w), (2000.0, 400.0));
    let from = op(&w).origins;
    assert_eq!((from.of(Number::Feed), from.of(Number::Plunge)), (Origin::Given, Origin::Given), "held is not typed");
    h.execute(&w, SetStockMaterial::new(&w, STEEL).expect("steel"));
    assert_eq!(pocket(&w), (2000.0, 400.0), "the steel row has F2600");
    h.execute(&w, EditOperationLinks::new(&w, "Op", Some("SLOW"), None).expect("tool"));
    assert_eq!(pocket(&w), (900.0, 225.0), "nobody typed the 2000");
    let mut p = seeded(&w, "2D Pocket", &t);
    if let OpParams::Pocket { feed, .. } = &mut p {
        *feed = 2500.0;
    }
    h.execute(&w, EditOperationParams::new(&w, "Op", p).expect("typed"));
    assert_eq!(pocket(&w).0, 2500.0, "typed");
    h.execute(&w, SetStockMaterial::new(&w, None).expect("no material"));
    assert_eq!(pocket(&w).0, 2000.0, "the limits hold for every number at a change");
}

/// The feed per tooth of a typed feed, kept with another tool, is held to the
/// machine, and the words say it.
#[test]
fn a_kept_feed_per_tooth_is_held_to_the_machine() {
    let (old, new) = (mill(1000.0, &[]), mill(1000.0, &[]));
    let new = Tool { rpm: old.rpm * 3.0, ..new };
    let (w, mut h) = doc(&[("OLD", old.clone()), ("NEW", new)]);
    h.execute(&w, CreateOperation::new(&w, "Op", "OLD", SrcRef::Stock, seeded(&w, "2D Pocket", &old)).expect("op"));
    let mut p = seeded(&w, "2D Pocket", &old);
    if let OpParams::Pocket { feed, .. } = &mut p {
        *feed = 2500.0;
    }
    h.execute(&w, EditOperationParams::new(&w, "Op", p).expect("typed"));
    let cmd = EditOperationLinks::new(&w, "Op", Some("NEW"), None).expect("tool");
    let words = cmd.kept().map(str::to_owned).unwrap_or_default();
    h.execute(&w, cmd);
    assert_eq!(pocket(&w).0, 2000.0, "the typed 2500 is over the machine: {words}");
    assert!(words.contains("needs F7500: held to the machine's 2000"), "{words}");
}

/// The tool runs S10000 F2000; the machine takes S5000. The feed keeps the
/// chip load at the speed that the machine can run, as a shipped tool that is
/// added to the document (#6537). The operation states no speed for it: the
/// speed is the tool's, and the check of the post names it.
#[test]
fn a_speed_over_the_spindle_gives_the_feed_that_keeps_the_chip_load() {
    let t = Tool { rpm: 10000.0, ..mill(2000.0, &[]) };
    let (w, mut h) = doc_at(&[("T", t.clone())], Some(5000.0));
    add(&w, &mut h, "2D Pocket", "T", &t);
    assert_eq!(pocket(&w), (1000.0, 250.0));
    assert_eq!(op(&w).spindle_rpm, None);
    assert_eq!(words(&w).as_deref(), Some("tool speed 10000 rpm is above the machine's 5000; feed 2000 -> 1000 mm/min (chip load kept); plunge feed 500 -> 250 mm/min (chip load kept)"));
    // The shipped way: the tool itself enters at the limit. The same feed.
    let mut shipped = AddTool::new(&w, "SHIPPED", t).expect("tool");
    assert!(shipped.clamp_to_spindle(&w).is_some_and(|l| l.contains("chip load kept")));
    h.execute(&w, shipped);
    let its = model::find_by_name(&w, "SHIPPED").and_then(|e| model::tool_of(&w, &e)).expect("tool");
    assert_eq!((its.rpm, its.feed), (5000.0, 1000.0));
    let OpParams::Pocket { feed, plunge_feed, .. } = seeded(&w, "2D Pocket", &its) else { panic!("a pocket") };
    assert_eq!((feed, plunge_feed), pocket(&w));
}

/// A drill keeps its feed per revolution in the same way.
#[test]
fn a_drill_over_the_spindle_keeps_its_feed_per_revolution() {
    let base = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog tool");
    let t = Tool { rpm: 8000.0, feed: 800.0, cutting: Vec::new(), ..base };
    let (w, _h) = doc_at(&[("D", t.clone())], Some(2000.0));
    let OpParams::Drill { feed, plunge_feed, .. } = seeded(&w, "Drill", &t) else { panic!("a drill") };
    assert_eq!((feed, plunge_feed), (200.0, 200.0));
}

/// The operation states its own speed: its feed is made for that speed, and
/// not a second time for the spindle.
#[test]
fn a_stated_speed_is_not_held_twice() {
    let t = Tool { rpm: 4000.0, ..mill(800.0, &[CuttingRow::plain(STEEL, 10000.0, 2600.0)]) };
    let (w, mut h) = doc_at(&[("T", t.clone())], Some(5000.0));
    add(&w, &mut h, "2D Pocket", "T", &t);
    let e = EditOperationParams::with_params_and_spindle_rpm(&w, "Op", op(&w).params, Some(4500.0), false).expect("speed");
    h.execute(&w, e);
    h.execute(&w, SetStockMaterial::new(&w, STEEL).expect("steel"));
    assert_eq!(pocket(&w).0, 1170.0, "0.26 mm for each revolution at S4500");
    assert_eq!(words(&w), None);
    // The limit is for the feed of that speed: 5000 at S10000 is 2250 at S4500.
    let t = Tool { rpm: 4000.0, ..mill(800.0, &[CuttingRow::plain(STEEL, 10000.0, 5000.0)]) };
    let (w, mut h) = doc_at(&[("T", t.clone())], None);
    add(&w, &mut h, "2D Pocket", "T", &t);
    let e = EditOperationParams::with_params_and_spindle_rpm(&w, "Op", op(&w).params, Some(4500.0), false).expect("speed");
    h.execute(&w, e);
    h.execute(&w, SetStockMaterial::new(&w, STEEL).expect("steel"));
    assert_eq!(pocket(&w), (2000.0, 400.0));
    assert_eq!(words(&w).as_deref(), Some("tool feed 2250 mm/min held to the machine's 2000; tool plunge feed 562 mm/min held to the machine's 400"));
}

/// A typed feed goes to a tool whose speed is above the spindle: its feed per
/// tooth is kept at the speed that the machine can run.
#[test]
fn a_kept_feed_is_made_for_the_speed_that_the_machine_runs() {
    let old = Tool { rpm: 4000.0, ..mill(800.0, &[]) };
    let new = Tool { rpm: 10000.0, ..mill(2000.0, &[]) };
    let (w, mut h) = doc_at(&[("OLD", old.clone()), ("NEW", new)], Some(5000.0));
    add(&w, &mut h, "2D Pocket", "OLD", &old);
    type_feed(&w, &mut h, 700.0);
    h.execute(&w, EditOperationLinks::new(&w, "Op", Some("NEW"), None).expect("tool"));
    assert_eq!(pocket(&w), (875.0, 250.0), "700 at S4000 is 875 at S5000; the plunge is the tool's 500, halved");
}

#[test]
fn the_page_says_a_held_feed_until_another_one_is_typed() {
    let t = mill(3000.0, &[]);
    let (w, mut h) = doc(&[("T", t.clone())]);
    add(&w, &mut h, "2D Pocket", "T", &t);
    assert_eq!(words(&w).as_deref(), Some("tool feed 3000 mm/min held to the machine's 2000; tool plunge feed 750 mm/min held to the machine's 400"));
    type_feed(&w, &mut h, 1500.0);
    assert_eq!(words(&w).as_deref(), Some("tool plunge feed 750 mm/min held to the machine's 400"));
    type_feed(&w, &mut h, 2000.0);
    assert_eq!(words(&w).as_deref(), Some("tool plunge feed 750 mm/min held to the machine's 400"), "the same number, typed");
    let slow = mill(900.0, &[]);
    let (w, mut h) = doc(&[("T", slow.clone())]);
    add(&w, &mut h, "2D Pocket", "T", &slow);
    assert_eq!(words(&w), None, "nothing to hold");
}

/// The page says a feed per tooth over the one that the tool states, beside a
/// number that stays as it was typed. Nothing is said at or under it, or for a
/// tool that states no feed or no speed.
#[test]
fn a_feed_per_tooth_over_the_tools_own_is_said() {
    // S9500 F1800 with four flutes.
    let t = mill(1800.0, &[]);
    let said = |tool: &Tool, feed: f64, speed: Option<f64>| {
        let w = new_world();
        let mut p = seeded(&w, "2D Pocket", &t);
        if let OpParams::Pocket { feed: f, .. } = &mut p {
            *f = feed;
        }
        let mut h = History::default();
        h.execute(&w, AddTool::new(&w, "T", t.clone()).expect("tool"));
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        h.execute(&w, CreateOperation::new(&w, "Op", "T", SrcRef::Stock, p).expect("op"));
        feed_hold::above_tool(&w, &Operation { spindle_rpm: speed, ..op(&w) }, tool)
    };
    assert_eq!(said(&t, 5000.0, Some(6667.0)).as_deref(), Some("0.187 mm/tooth, T states 0.047"));
    assert_eq!(said(&t, 3600.0, None).as_deref(), Some("0.095 mm/tooth, T states 0.047"));
    assert_eq!(said(&t, 1800.0, Some(4000.0)).as_deref(), Some("0.113 mm/tooth, T states 0.047"), "a typed speed alone makes it more");
    for (feed, speed) in [(1800.0, None), (1801.0, None), (1000.0, None), (1263.0, Some(6667.0)), (1800.0, Some(12000.0))] {
        assert_eq!(said(&t, feed, speed), None, "F{feed} S{speed:?}");
    }
    let per_rev = Tool { flutes: None, ..t.clone() };
    assert_eq!(said(&per_rev, 3600.0, None).as_deref(), Some("0.379 mm/rev, T states 0.189"));
    for none in [Tool { feed: 0.0, ..t.clone() }, Tool { rpm: 0.0, ..t.clone() }] {
        assert_eq!(said(&none, 9000.0, Some(6667.0)), None, "S{} F{}", none.rpm, none.feed);
    }
}

/// A typed feed is not raised for a smaller, faster tool, and the note names what
/// that tool states; a larger one takes the feed down and gets no note.
#[test]
fn a_typed_feed_on_a_smaller_tool_stays_and_is_said() {
    let base = |d: f64, rpm: f64, feed: f64| Tool { diameter: d, shank_d: d, rpm, ..mill(feed, &[]) };
    let (large, small) = (base(10.0, 5800.0, 3000.0), base(6.0, 9500.0, 1800.0));
    for (from, to, typed, stays, note) in [(&large, &small, 2900.0, 2900.0, Some("0.076 mm/tooth, NEW states 0.047")), (&small, &large, 1700.0, 1037.0, None)] {
        let (w, mut h) = (new_world(), History::default());
        h.execute(&w, AddTool::new(&w, "OLD", from.clone()).expect("old"));
        h.execute(&w, AddTool::new(&w, "NEW", to.clone()).expect("new"));
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        add(&w, &mut h, "2D Pocket", "OLD", from);
        type_feed(&w, &mut h, typed);
        h.execute(&w, EditOperationLinks::new(&w, "Op", Some("NEW"), None).expect("tool"));
        assert_eq!(pocket(&w).0, stays);
        assert_eq!(feed_hold::above_tool(&w, &op(&w), to).as_deref(), note);
    }
}

/// The limit of a typed feed reads the feed of the new tool at a speed that the
/// machine runs: S10000 F2000 on a spindle of 5000 is F1000.
#[test]
fn a_typed_feed_is_limited_by_the_feed_at_the_speed_of_the_machine() {
    let (old, new) = (Tool { rpm: 2000.0, ..mill(400.0, &[]) }, Tool { rpm: 10000.0, ..mill(2000.0, &[]) });
    let (w, mut h) = doc_at(&[("OLD", old.clone()), ("NEW", new)], Some(5000.0));
    add(&w, &mut h, "2D Pocket", "OLD", &old);
    type_feed(&w, &mut h, 700.0);
    h.execute(&w, EditOperationLinks::new(&w, "Op", Some("NEW"), None).expect("tool"));
    assert_eq!(pocket(&w).0, 1000.0, "700 x 5000 / 2000 is 1750");
}

/// A lathe does not run a pocket: it moves no number of it, and the mill finds the
/// path as it was. A slower mill after the lathe holds the feed. A move to a setup
/// on a lathe is the same.
#[test]
fn a_machine_that_does_not_run_the_operation_moves_no_number() {
    let t = mill(1800.0, &[]);
    let (w, mut h) = doc(&[("T", t.clone())]);
    add(&w, &mut h, "2D Pocket", "T", &t);
    let first = op(&w);
    let machine = |kind: &str, feed: f64| {
        let axes = ["X", "Y", "Z"].map(|n| AxisLimits { name: n.into(), feed: Some(feed), ..Default::default() }).to_vec();
        Machine { model: format!("{kind} {feed}"), kind: Some(kind.into()), axes, ..Default::default() }
    };
    let load = |h: &mut History, kind: &str, feed: f64| {
        h.execute(&w, LoadMachine::new(&w, "n.mch".into(), Some(machine(kind, feed))).expect("machine"));
    };
    load(&mut h, "lathe", 300.0);
    assert_eq!(op(&w).params, first.params, "on the lathe");
    load(&mut h, "mill", 700.0);
    assert_eq!(pocket(&w), (700.0, 450.0), "on a slower mill");
    load(&mut h, "mill", 2000.0);
    assert_eq!(pocket(&w), (1800.0, 450.0), "the feeds of the tool again");
    for _ in 0..3 {
        h.undo(&w);
    }
    assert_eq!(op(&w), first);
    use camcraft_app::commands::{CreateSetup, SetOperationSetup, SetSetupMachine};
    h.execute(&w, CreateSetup::new(&w, None, None).expect("setup"));
    h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("setup"));
    for (kind, feeds) in [("lathe", (1800.0, 400.0)), ("mill", (300.0, 300.0))] {
        h.execute(&w, SetSetupMachine::new(&w, "Setup2", Some(("l.mch".into(), Some(machine(kind, 300.0))))).expect("mount"));
        h.execute(&w, SetOperationSetup::new(&w, "Op", Some("Setup2")).expect("move"));
        assert_eq!(pocket(&w), feeds, "moved to a {kind}");
        h.undo(&w);
        h.undo(&w);
    }
}
