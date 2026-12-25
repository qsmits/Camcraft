//! The feeds that a tool gives to an operation, at their limits: a machine
//! that is slower than the tool, a cut that can drive Z, and a tool that
//! states no feed.
//!
//! Gate map: covers app::cutting_limits (FeedHold), app::operation
//! (seed_for_tool, tool_seed, origins), app::tool_change.
//! Provenance: our own tests over our own commands.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationLinks, EditOperationParams, History, LoadMachine, SetStock, SetStockMaterial};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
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
    let (w, mut h) = (new_world(), History::default());
    let axis = |name: &str, feed: f64| AxisLimits { name: name.into(), feed: Some(feed), ..Default::default() };
    let axes = vec![axis("X", 2000.0), axis("Y", 2000.0), axis("Z", 400.0)];
    let m = Machine { model: "M".into(), kind: Some("mill".into()), axes, ..Default::default() };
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

fn pocket(w: &World) -> (f64, f64) {
    let op = model::find_by_name(w, "Op").and_then(|e| model::operation_of(w, &e)).expect("op");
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
/// what they give is held too. A typed number stays, also over the limit: the
/// post refuses that one with the axis and both numbers.
#[test]
fn a_held_feed_still_follows_and_a_typed_one_stays() {
    let t = mill(3000.0, &[CuttingRow::plain(STEEL, 9000.0, 2600.0)]);
    let slow = mill(900.0, &[]);
    let (w, mut h) = doc(&[("T", t.clone()), ("SLOW", slow)]);
    h.execute(&w, CreateOperation::new(&w, "Op", "T", SrcRef::Stock, seeded(&w, "2D Pocket", &t)).expect("op"));
    assert_eq!(pocket(&w), (2000.0, 400.0));
    h.execute(&w, SetStockMaterial::new(&w, STEEL).expect("steel"));
    assert_eq!(pocket(&w), (2000.0, 400.0), "the steel row has F2600");
    h.execute(&w, EditOperationLinks::new(&w, "Op", Some("SLOW"), None).expect("tool"));
    assert_eq!(pocket(&w), (900.0, 225.0), "nobody typed the 2000");
    let mut p = seeded(&w, "2D Pocket", &t);
    if let OpParams::Pocket { feed, .. } = &mut p {
        *feed = 2500.0;
    }
    h.execute(&w, EditOperationParams::new(&w, "Op", p).expect("typed"));
    h.execute(&w, SetStockMaterial::new(&w, None).expect("no material"));
    assert_eq!(pocket(&w).0, 2500.0, "typed");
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
        *feed = 1500.0;
    }
    h.execute(&w, EditOperationParams::new(&w, "Op", p).expect("typed"));
    let cmd = EditOperationLinks::new(&w, "Op", Some("NEW"), None).expect("tool");
    let words = cmd.kept().map(str::to_owned).unwrap_or_default();
    h.execute(&w, cmd);
    assert_eq!(pocket(&w).0, 2000.0, "three times 1500 is over the machine: {words}");
    assert!(words.contains("needs F4500: held to the machine's 2000"), "{words}");
}
