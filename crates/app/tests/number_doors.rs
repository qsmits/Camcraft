//! Every door that changes what an operation is made for gives the same
//! numbers: another tool, another material, another setup, a paste, a typed
//! speed, an edit of the tool, a suggestion, another machine.
//!
//! Gate map: covers app::operation (numbers, origins, feed_hold), app::commands
//! (follow, SetOperationSetup, PasteOperation, EditOperationParams,
//! EditOperationLinks, ChangeTool, ApplyCuttingData, LoadMachine,
//! SetStockMaterial), app::tool_change.
//! Provenance: our own tests; F = fz z n of any machining handbook.

use camcraft_app::commands::{
    ActivateSetup, AddTool, ApplyCuttingData, ChangeOperationKind, ChangeTool, CreateOperation, CreateSetup, EditOperationLinks, EditOperationParams, GenerateOperation, History, LoadMachine,
    PasteOperation, RenameTool, SetOperationSetup, SetStock, SetStockMaterial, remember,
};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, feed_rating, seed_for_tool, seed_params};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, project};
use flecs_ecs::prelude::World;

const STEEL: WorkMaterial = WorkMaterial::MildSteel;

fn shipped(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

fn mill(d: f64, z: u32, rpm: f64, feed: f64) -> Tool {
    Tool { diameter: d, flutes: Some(z), rpm, feed, flute_len: 2.0 * d, shank_d: d, cutting: Vec::new(), tool_material: Some(ToolMaterial::Carbide), ..shipped("EM-1000-4FL") }
}

fn drill(d: f64, rpm: f64, feed: f64) -> Tool {
    Tool { diameter: d, rpm, feed, shank_d: d, cutting: Vec::new(), tool_material: Some(ToolMaterial::Carbide), ..shipped("DR-0600") }
}

fn in_steel(t: Tool, rpm: f64, feed: f64) -> Tool {
    Tool { cutting: vec![CuttingRow::plain(Some(STEEL), rpm, feed)], ..t }
}

struct Doc {
    w: World,
    h: History,
}

impl Doc {
    fn new(tools: &[(&str, Tool)]) -> Self {
        let mut d = Self { w: new_world(), h: History::default() };
        for (n, t) in tools {
            d.h.execute(&d.w, AddTool::new(&d.w, n, t.clone()).expect("tool"));
        }
        d.stock();
        d
    }

    fn stock(&mut self) {
        self.h.execute(&self.w, SetStock::new(&self.w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    }

    fn machine(&mut self, rpm: Option<f64>, across: f64, down: f64) {
        let axis = |name: &str, feed: f64| AxisLimits { name: name.into(), feed: Some(feed), ..Default::default() };
        let axes = vec![axis("X", across), axis("Y", across), axis("Z", down)];
        let m = Machine { model: "M".into(), kind: Some("mill".into()), spindle_max: rpm, axes, ..Default::default() };
        self.h.execute(&self.w, LoadMachine::new(&self.w, "m.mch".into(), Some(m)).expect("machine"));
    }

    fn tool(&self, name: &str) -> Tool {
        model::find_by_name(&self.w, name).and_then(|e| model::tool_of(&self.w, &e)).expect("tool")
    }

    fn named(&self, name: &str) -> Operation {
        model::find_by_name(&self.w, name).and_then(|e| model::operation_of(&self.w, &e)).expect("operation")
    }

    fn op(&self) -> Operation {
        self.named("Op")
    }

    fn add(&mut self, kind: &str, name: &str, tool: &str) {
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
        seed_for_tool(&self.w, &mut p, &self.tool(tool));
        self.h.execute(&self.w, CreateOperation::new(&self.w, name, tool, SrcRef::Stock, p).expect("operation"));
    }

    fn take(&mut self, tool: &str) {
        self.h.execute(&self.w, EditOperationLinks::new(&self.w, "Op", Some(tool), None).expect("tool change"));
    }

    fn material(&mut self, m: Option<WorkMaterial>) {
        self.h.execute(&self.w, SetStockMaterial::new(&self.w, m).expect("material"));
    }

    fn type_feeds(&mut self, feed: Option<f64>, plunge: Option<f64>) {
        let mut p = self.op().params;
        let (f, d) = feeds_mut(&mut p);
        (*f, *d) = (feed.unwrap_or(*f), plunge.unwrap_or(*d));
        self.h.execute(&self.w, EditOperationParams::new(&self.w, "Op", p).expect("typed"));
    }

    fn type_speed(&mut self, rpm: Option<f64>) {
        self.h.execute(&self.w, EditOperationParams::with_spindle_rpm(&self.w, "Op", rpm).expect("typed speed"));
    }

    /// The tool as its editor changes it.
    fn edit(&mut self, name: &str, change: impl FnOnce(&mut Tool)) {
        let mut t = self.tool(name);
        change(&mut t);
        self.h.execute(&self.w, ChangeTool::new(&self.w, name, t).expect("tool edit"));
    }

    /// (feed, plunge feed).
    fn feeds(&self) -> (f64, f64) {
        feeds(&self.op())
    }
}

fn feeds_mut(p: &mut OpParams) -> (&mut f64, &mut f64) {
    match p {
        OpParams::Pocket { feed, plunge_feed, .. }
        | OpParams::Face { feed, plunge_feed, .. }
        | OpParams::Drill { feed, plunge_feed, .. }
        | OpParams::Thread { feed, plunge_feed, .. }
        | OpParams::Finish3D { feed, plunge_feed, .. } => (feed, plunge_feed),
        other => panic!("no feeds: {other:?}"),
    }
}

fn feeds(op: &Operation) -> (f64, f64) {
    let mut p = op.params.clone();
    let (f, d) = feeds_mut(&mut p);
    (*f, *d)
}

/// Two tools that state the same feed per minute. The feed that nobody
/// typed is still that of the tool at the speed that stands now.
#[test]
fn an_untyped_feed_is_never_a_number_that_was_left() {
    let mut d = Doc::new(&[("D10", mill(10.0, 4, 5800.0, 3000.0)), ("D5", mill(5.0, 4, 8700.0, 3000.0))]);
    d.add("2D Pocket", "Op", "D10");
    d.type_speed(Some(1500.0));
    d.take("D5");
    assert_eq!((d.op().spindle_rpm, d.feeds()), (Some(3000.0), (1034.0, 258.0)), "0.086 mm per tooth of the D5");

    let mut d = Doc::new(&[("D10", drill(10.0, 3000.0, 600.0)), ("D5", drill(5.0, 4500.0, 600.0))]);
    d.add("Drill", "Op", "D10");
    d.type_speed(Some(900.0));
    assert_eq!(d.feeds(), (180.0, 180.0), "0.2 mm per revolution");
    d.take("D5");
    assert_eq!((d.op().spindle_rpm, d.feeds()), (Some(1800.0), (240.0, 240.0)), "0.133 mm per revolution");
}

/// Another setup with another material is a change of material, for a move and
/// for a paste, and for a typed feed too.
#[test]
fn a_move_and_a_paste_take_the_numbers_of_the_material_there() {
    for typed in [false, true] {
        let t = in_steel(mill(10.0, 4, 5800.0, 3000.0), 1500.0, 120.0);
        let mut d = Doc { w: new_world(), h: History::default() };
        d.h.execute(&d.w, AddTool::new(&d.w, "T", t).expect("tool"));
        d.h.execute(&d.w, CreateSetup::new(&d.w, None, None).expect("setup"));
        d.stock();
        d.h.execute(&d.w, CreateSetup::new(&d.w, None, Some("Setup1")).expect("setup"));
        d.h.execute(&d.w, ActivateSetup::new(&d.w, Some("Setup1")).expect("active"));
        d.add("2D Pocket", "Op", "T");
        if typed {
            d.type_feeds(Some(2900.0), None);
        }
        d.h.execute(&d.w, ActivateSetup::new(&d.w, Some("Setup2")).expect("active"));
        d.stock();
        d.material(Some(STEEL));
        let before = d.op();
        assert_eq!(feeds(&before), if typed { (2900.0, 750.0) } else { (3000.0, 750.0) }, "the first setup has no material");
        // F2900 at S5800 with four flutes is 0.125 mm per tooth: F750 at S1500.
        let there = if typed { (750.0, 30.0) } else { (120.0, 30.0) };
        let mut copy = remember(&d.w, &before);
        copy.setup = Some("Setup2".into());
        d.h.execute(&d.w, PasteOperation::new(&d.w, "Copy", copy, Vec::new()).expect("paste"));
        assert_eq!(feeds(&d.named("Copy")), there, "pasted, typed: {typed}");
        d.h.execute(&d.w, SetOperationSetup::new(&d.w, "Op", Some("Setup2")).expect("move"));
        assert_eq!(d.feeds(), there, "moved, typed: {typed}");
        d.h.undo(&d.w);
        assert_eq!(d.op(), before, "one undo step");
        d.h.redo(&d.w);
        d.h.execute(&d.w, SetOperationSetup::new(&d.w, "Op", Some("Setup1")).expect("move back"));
        assert_eq!(d.feeds(), feeds(&before), "and back, typed: {typed}");
    }
}

/// A typed speed alone: the feeds that nobody typed follow it, up and down, and
/// go back when the speed is cleared. A typed feed stays.
#[test]
fn an_untyped_feed_follows_a_typed_speed() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 5800.0, 3000.0))]);
    d.add("2D Pocket", "Op", "T");
    d.type_speed(Some(1500.0));
    assert_eq!(d.feeds(), (775.0, 193.0));
    d.type_speed(None);
    assert_eq!(d.feeds(), (3000.0, 750.0));
    d.type_feeds(Some(900.0), None);
    d.type_speed(Some(2900.0));
    assert_eq!(d.feeds(), (900.0, 375.0), "the typed feed stays, the plunge feed follows");
    d.type_feeds(Some(800.0), None);
    d.type_speed(Some(1450.0));
    d.take("T");
    assert_eq!(d.feeds(), (800.0, 187.0), "typed for the speed that stands");
}

/// A patch that names the speed and the feed states both, also a feed that is
/// the same number as before; a new operation with a speed gets the feed of it.
#[test]
fn a_patch_with_a_speed_moves_only_what_it_does_not_name() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 5800.0, 3000.0))]);
    d.add("2D Pocket", "Op", "T");
    let both = serde_json::json!({ "spindle_rpm": 1500.0, "feed": 3000.0 });
    d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &both).expect("patch"));
    assert_eq!(d.feeds(), (3000.0, 193.0), "the feed was named");
    let mut seed = seed_params(KindInfo::ALL.iter().position(|k| k.label == "2D Pocket").expect("kind"));
    seed_for_tool(&d.w, &mut seed, &d.tool("T"));
    let new = CreateOperation::with_params_patch(&d.w, "New", "T", SrcRef::Stock, seed, Some(&serde_json::json!({ "spindle_rpm": 1500.0 }))).expect("new");
    d.h.execute(&d.w, new);
    assert_eq!(feeds(&d.named("New")), (775.0, 193.0));
    d.edit("T", |t| t.feed = 1500.0);
    assert_eq!(feeds(&d.named("New")), (387.0, 96.0), "nobody typed it");
}

/// An edit of the tool and another machine reach the operations that exist: what
/// nobody typed follows, in one undo step, and the operation reads out of date.
#[test]
fn an_edited_tool_and_another_machine_reach_their_operations() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 5800.0, 3000.0)), ("SAME", mill(10.0, 4, 5800.0, 1000.0))]);
    d.add("Face", "Op", "T");
    d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op").expect("generate"));
    let made = d.op();
    assert!(made.stamp.is_some());
    d.edit("T", |t| t.feed = 1000.0);
    assert_eq!((d.feeds(), d.op().stamp), ((1000.0, 250.0), None), "follows, and out of date");
    d.h.undo(&d.w);
    assert_eq!((d.op(), d.tool("T").feed), (made.clone(), 3000.0), "one undo step");
    d.h.redo(&d.w);
    assert_eq!((d.feeds(), d.tool("T").feed), ((1000.0, 250.0), 1000.0));
    d.take("SAME");
    assert_eq!(d.feeds(), (1000.0, 250.0));
    d.h.undo(&d.w);
    d.h.undo(&d.w);
    d.machine(None, 1000.0, 200.0);
    assert_eq!((d.feeds(), d.op().stamp), ((1000.0, 200.0), None), "held to the machine");
    d.h.undo(&d.w);
    assert_eq!(d.op(), made);
    // What gives no number changes none, and the path stays good.
    d.edit("T", |t| t.shank_len += 5.0);
    assert_eq!(d.op(), made, "the shank gives no number");
}

/// "Use suggestion" on one of two operations with one tool: the other one gets
/// the speed of it, and so the feed.
#[test]
fn a_suggestion_reaches_the_other_operation_of_the_tool() {
    let mut d = Doc::new(&[("T", mill(6.0, 4, 9500.0, 1800.0))]);
    d.material(Some(STEEL));
    d.add("2D Pocket", "Op", "T");
    d.add("2D Pocket", "Other", "T");
    let typed = d.op();
    d.h.execute(&d.w, ApplyCuttingData::new(&d.w, "Op").expect("suggestion"));
    let row = d.tool("T").cutting.iter().find(|r| r.material == Some(STEEL)).cloned().expect("a steel row");
    assert_ne!(row.feed, 1800.0, "else this proves nothing");
    for name in ["Op", "Other"] {
        assert_eq!(feeds(&d.named(name)), (row.feed, (row.feed * 0.25).floor()), "{name}");
    }
    d.h.undo(&d.w);
    assert_eq!(d.op(), typed);
}

/// A Drill and a Thread get no feed that the post refuses, also under a typed
/// speed over that of the tool.
#[test]
fn a_change_never_feeds_a_drill_or_a_thread_mill_over_what_its_tool_states() {
    let mut d = Doc::new(&[("A", drill(6.0, 7500.0, 115.0)), ("B", drill(6.0, 7500.0, 100.0))]);
    d.add("Drill", "Op", "A");
    d.type_speed(Some(11000.0));
    assert_eq!(d.feeds(), (115.0, 115.0));
    d.take("B");
    assert_eq!(d.feeds(), (100.0, 100.0), "not 147");
    d.type_feeds(Some(80.0), Some(80.0));
    d.take("A");
    assert_eq!(d.feeds(), (80.0, 80.0));
    // A typed feed over the rating of the next tool, and of the next material.
    d.type_feeds(Some(115.0), Some(115.0));
    d.take("B");
    assert_eq!(d.feeds(), (100.0, 100.0));
    d.edit("B", |t| t.cutting = vec![CuttingRow::plain(Some(STEEL), 7500.0, 60.0)]);
    d.material(Some(STEEL));
    assert_eq!(d.feeds(), (60.0, 60.0));
    // The number that the post judges by, and a thread mill, which it reads
    // from the parameters.
    assert_eq!(feed_rating::rated_feed(&d.tool("B"), Some(STEEL), None), Some(60.0));
    let thread = |feed: f64| Tool { feed, ..shipped("TM-0600-P125") };
    let mut d = Doc::new(&[("A", thread(400.0)), ("B", thread(300.0))]);
    d.add("Thread", "Op", "A");
    d.type_speed(Some(12000.0));
    d.take("B");
    assert_eq!(d.feeds().0, 300.0);
    assert_eq!(feed_rating::problems(&d.w), Vec::<String>::new());
}

/// Each feed is held to the axis that it drives: a typed plunge feed to Z, and
/// the feed of a finish that can go down a wall too.
#[test]
fn a_typed_feed_is_held_to_the_axis_that_it_drives() {
    let tools = [("A", mill(10.0, 4, 6000.0, 1000.0)), ("B", mill(5.0, 4, 12000.0, 2800.0))];
    for (kind, speed) in [("2D Pocket", None), ("2D Pocket", Some(6000.0)), ("3D Finish", None), ("3D Finish", Some(6000.0))] {
        let mut d = Doc::new(&tools);
        d.machine(None, 3000.0, 300.0);
        d.add(kind, "Op", "A");
        d.type_feeds(Some(290.0), Some(240.0));
        d.type_speed(speed);
        d.take("B");
        let across = if kind == "3D Finish" { 300.0 } else { 580.0 };
        assert_eq!(d.feeds(), (across, 300.0), "{kind}, speed {speed:?}");
        // A slower machine leaves a typed number to the check of the post; the
        // next change holds it, and on the first machine it is the typed one.
        d.type_feeds(Some(200.0), Some(200.0));
        d.machine(None, 150.0, 100.0);
        assert_eq!(d.feeds(), (200.0, 200.0), "{kind}, a slower machine");
        d.material(Some(STEEL));
        assert_eq!(d.feeds(), (if kind == "3D Finish" { 100.0 } else { 150.0 }, 100.0), "{kind}, then steel");
        d.machine(None, 3000.0, 300.0);
        d.material(None);
        assert_eq!(d.feeds(), (200.0, 200.0), "{kind}, and back");
    }
}

/// A typed feed counts from what was typed, also after several changes: it never
/// ends above that and the own feed of the tool that is there, and the first
/// tool gives it again.
#[test]
fn a_typed_feed_counts_from_what_was_typed() {
    let mut d = Doc::new(&[("A", mill(10.0, 2, 3000.0, 600.0)), ("B", mill(4.0, 4, 12000.0, 4000.0)), ("C", mill(6.0, 4, 6000.0, 500.0)), ("BIG", mill(20.0, 2, 1500.0, 400.0))]);
    d.add("2D Pocket", "Op", "A");
    d.type_feeds(Some(500.0), Some(100.0));
    let mut end = Vec::new();
    for t in ["B", "C", "BIG", "C", "A"] {
        d.take(t);
        end.push(d.feeds().0);
    }
    assert_eq!((end, d.feeds().1), (vec![4000.0, 500.0, 250.0, 500.0, 500.0], 100.0));
    // The record is in the file, and follows a new name of the tool.
    d.take("C");
    let back = new_world();
    project::open(&back, &project::save_text(&d.w).expect("save")).expect("open");
    let mut d = Doc { w: back, h: History::default() };
    d.h.execute(&d.w, RenameTool::new(&d.w, "A", "FIRST").expect("name"));
    d.take("FIRST");
    assert_eq!(d.feeds(), (500.0, 100.0));
}

/// Two tools that are faster than the spindle: each change counts with the speed
/// that runs, so the typed feed does not shrink.
#[test]
fn a_typed_feed_stays_between_tools_that_are_faster_than_the_spindle() {
    let fast = || mill(2.0, 4, 28000.0, 1800.0);
    let mut d = Doc::new(&[("A", fast()), ("B", fast())]);
    d.machine(Some(12000.0), 5000.0, 5000.0);
    d.add("2D Pocket", "Op", "A");
    assert_eq!(d.feeds().0, 771.0, "F1800 at S28000 is F771 at S12000");
    d.type_feeds(Some(700.0), None);
    for t in ["B", "A", "B", "A"] {
        d.take(t);
        assert_eq!(d.feeds().0, 700.0, "{t}");
    }
}

/// The plunge feed of a Face follows also where the typed feed is the number of
/// the new row.
#[test]
fn the_plunge_feed_of_a_face_follows_beside_a_typed_feed() {
    for typed in [120.0, 121.0] {
        let mut d = Doc::new(&[("T", in_steel(mill(10.0, 4, 5800.0, 3000.0), 1500.0, 120.0)), ("S", mill(6.0, 4, 9500.0, typed))]);
        d.add("Face", "Op", "T");
        d.type_feeds(Some(typed), None);
        d.take("S");
        assert_eq!(d.feeds().1, 30.0, "typed F{typed}, another tool");
        d.h.undo(&d.w);
        d.material(Some(STEEL));
        assert_eq!(d.feeds().1, 30.0, "typed F{typed}, steel");
    }
}

/// Another kind of operation: the untyped feeds are those of the kind.
#[test]
fn another_kind_takes_the_feeds_of_its_tool() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 5800.0, 3000.0))]);
    d.add("Face", "Op", "T");
    d.type_speed(Some(2900.0));
    let pocket = KindInfo::ALL.iter().position(|k| k.label == "2D Pocket").expect("kind");
    d.h.execute(&d.w, ChangeOperationKind::new(&d.w, "Op", pocket).expect("kind"));
    assert_eq!(d.feeds(), (1500.0, 375.0));
}
