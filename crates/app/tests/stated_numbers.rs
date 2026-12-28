//! A number that the user gives is his from the moment that he gives it, also where it is
//! the one that stood there; a speed and a feed that he gives together stand as they are;
//! the maximum chip load of a tool holds each feed that the program gives, and the post
//! names a typed one that is over it.
//!
//! Gate map: covers app::operation (numbers, landing, origins, chip_limit),
//! app::chip_pair, app::commands (EditOperationParams, follow), app::mcp (edit_operation,
//! edit_tool).
//! Provenance: our own tests; F = fz z n of any machining handbook.

use camcraft_app::chip_pair;
use camcraft_app::commands::{AddTool, ApplyCuttingData, ChangeTool, CreateOperation, EditOperationLinks, EditOperationParams, GenerateOperation, History, LoadMachine, SetStock, SetStockMaterial};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::mcp::Server;
use camcraft_app::model;
use camcraft_app::operation::origins::{Number, Origin};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

const STEEL: WorkMaterial = WorkMaterial::MildSteel;
const ALU: WorkMaterial = WorkMaterial::Aluminium6061;

fn mill(d: f64, z: u32, rpm: f64, feed: f64) -> Tool {
    let t = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog tool");
    Tool { diameter: d, flutes: Some(z), rpm, feed, flute_len: 3.0 * d, shank_d: d, cutting: Vec::new(), tool_material: Some(ToolMaterial::Carbide), ..t }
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
        d.h.execute(&d.w, SetStock::new(&d.w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        d
    }

    fn add(&mut self, kind: &str, tool: &str) {
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
        seed_for_tool(&self.w, &mut p, &self.tool(tool));
        self.h.execute(&self.w, CreateOperation::new(&self.w, "Op", tool, SrcRef::Stock, p).expect("operation"));
    }

    fn machine(&mut self, max: Option<f64>, xy: Option<f64>) {
        let axis = |n: &str| AxisLimits { name: n.into(), feed: xy, ..Default::default() };
        let m = Machine { model: "M".into(), kind: Some("mill".into()), spindle_max: max, axes: vec![axis("X"), axis("Y")], ..Default::default() };
        self.h.execute(&self.w, LoadMachine::new(&self.w, format!("m{max:?}{xy:?}.mch"), Some(m)).expect("machine"));
    }

    fn material(&mut self, m: Option<WorkMaterial>) {
        self.h.execute(&self.w, SetStockMaterial::new(&self.w, m).expect("material"));
    }

    fn take(&mut self, tool: &str) {
        self.h.execute(&self.w, EditOperationLinks::new(&self.w, "Op", Some(tool), None).expect("tool change"));
    }

    fn patch(&mut self, patch: Value) {
        self.h.execute(&self.w, EditOperationParams::with_params_patch(&self.w, "Op", &patch).expect("patch"));
    }

    fn edit(&mut self, name: &str, edit: impl FnOnce(&mut Tool)) {
        let mut t = self.tool(name);
        edit(&mut t);
        self.h.execute(&self.w, ChangeTool::new(&self.w, name, t).expect("tool edit"));
    }

    fn tool(&self, name: &str) -> Tool {
        model::find_by_name(&self.w, name).and_then(|e| model::tool_of(&self.w, &e)).expect("tool")
    }

    fn op(&self) -> Operation {
        model::find_by_name(&self.w, "Op").and_then(|e| model::operation_of(&self.w, &e)).expect("operation")
    }

    fn feeds(&self) -> (f64, f64) {
        match self.op().params {
            OpParams::Pocket { feed, plunge_feed, .. } | OpParams::Contour { feed, plunge_feed, .. } | OpParams::Drill { feed, plunge_feed, .. } | OpParams::Thread { feed, plunge_feed, .. } => (feed, plunge_feed),
            other => panic!("no feeds: {other:?}"),
        }
    }

    /// The document as a file, changed by `edit` on the operation's object, and open again.
    fn reopened(&self, edit: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Self {
        let mut file: Value = serde_json::from_str(&camcraft_app::project::save_text(&self.w).expect("save")).expect("json");
        let op = file["entities"].as_array_mut().expect("entities").iter_mut().find_map(|e| e.get_mut("operation").and_then(Value::as_object_mut)).expect("operation");
        edit(op);
        let w = new_world();
        camcraft_app::project::open(&w, &file.to_string()).expect("open");
        Self { w, h: History::default() }
    }

    fn chip(&self) -> Option<chip_pair::Finding> {
        chip_pair::of_entity(&self.w, &model::find_by_name(&self.w, "Op").expect("op"))
    }
}

/// The F1200 that is typed beside another speed is the number of before, and it is typed all
/// the same.
#[test]
fn the_number_of_before_that_is_typed_again_is_typed() {
    for together in [false, true] {
        let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 1200.0)), ("U", mill(10.0, 4, 2000.0, 100.0))]);
        d.add("2D Pocket", "T");
        assert_eq!(d.op().origins.of(Number::Feed), Origin::Given);
        if together {
            d.patch(json!({ "spindle_rpm": 8000.0, "feed": 1200.0 }));
        } else {
            d.patch(json!({ "spindle_rpm": 8000.0 }));
            assert_eq!(d.feeds(), (2400.0, 600.0), "nobody typed the feed");
            d.patch(json!({ "feed": 1200.0 }));
        }
        assert_eq!((d.op().spindle_rpm, d.feeds()), (Some(8000.0), (1200.0, 300.0)), "together: {together}");
        assert_eq!((d.op().origins.of(Number::Feed), d.op().origins.of(Number::Plunge)), (Origin::Typed, Origin::Given));
        d.take("U");
        assert_eq!(d.feeds().0, 1200.0, "0.0375 mm for each tooth stays");
    }
    // The number that the tool gives, typed: it does not follow another tool any more.
    let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 1200.0)), ("U", mill(10.0, 4, 4000.0, 3000.0))]);
    d.add("2D Pocket", "T");
    d.patch(json!({ "feed": 1200.0 }));
    d.take("U");
    assert_eq!(d.feeds().0, 1200.0);
}

/// The feed that the maker of a tool allows holds a new operation, a typed speed, another
/// material, another tool and a suggestion, the plunge feed and a thread mill too.
#[test]
fn a_feed_of_the_program_is_never_over_the_maximum_chip_load_of_the_tool() {
    let mut d = Doc::new(&[("T", Tool { max_chip_load: Some(0.04), ..mill(10.0, 4, 5800.0, 3000.0) })]);
    d.add("2D Pocket", "T");
    assert_eq!(d.feeds(), (928.0, 232.0));
    let held = |feed: f64| Tool { max_chip_load: Some(0.04), ..mill(10.0, 4, 10000.0, feed) };
    let row = |t: Tool| Tool { cutting: vec![CuttingRow::plain(Some(STEEL), 5000.0, 2000.0)], ..t };
    let start = |tool: &str| {
        let mut d = Doc::new(&[("A", mill(10.0, 4, 10000.0, 4000.0)), ("T", row(held(3000.0))), ("P", held(9000.0))]);
        d.add("2D Pocket", tool);
        d
    };
    let mut d = start("T");
    assert_eq!(d.feeds(), (1600.0, 400.0), "new: 0.040 mm for each of four teeth at S10000");
    assert!(d.chip().is_none(), "{:?}", d.chip());
    d.patch(json!({ "spindle_rpm": 6000.0 }));
    assert_eq!(d.feeds().0, 960.0, "a typed speed");
    let mut d = start("T");
    d.material(Some(STEEL));
    assert_eq!(d.feeds().0, 800.0, "the row of a material");
    let mut d = start("A");
    assert_eq!(d.feeds(), (4000.0, 1000.0), "a tool without a maximum");
    d.take("P");
    assert_eq!(d.feeds(), (1600.0, 400.0), "another tool");
    let mut d = start("P");
    assert_eq!(d.feeds(), (1600.0, 400.0), "and a quarter of it down");
    d.edit("P", |t| t.max_chip_load = Some(0.02));
    assert_eq!(d.feeds(), (800.0, 200.0), "an edit of the maximum");
    d.edit("P", |t| t.max_chip_load = Some(0.005));
    d.material(Some(ALU));
    d.h.execute(&d.w, ApplyCuttingData::new(&d.w, "Op").expect("suggestion"));
    let rpm = camcraft_app::posting::posted_rpm_in(&d.w, &d.op(), &d.tool("P"));
    assert_eq!(d.feeds().0, (0.02 * rpm + 1e-6).floor(), "a suggestion at S{rpm}");
    assert!(d.chip().is_none(), "{:?}", d.chip());
    let row = d.tool("P").cutting.iter().find(|r| r.material == Some(ALU)).map(|r| (r.rpm, r.feed));
    assert_eq!(row, Some((rpm, d.feeds().0)), "the tool gets no more either");
    // With a speed of its own the operation gets the suggestion alone.
    d.patch(json!({ "spindle_rpm": 3000.0 }));
    d.h.execute(&d.w, ApplyCuttingData::new(&d.w, "Op").expect("suggestion"));
    let rpm = d.op().spindle_rpm.expect("its own speed");
    assert_eq!((d.feeds().0, d.op().origins.of(Number::Feed)), ((0.02 * rpm + 1e-6).floor(), Origin::Given), "at S{rpm}");
}

/// A typed feed over the maximum of the tool stays, and the post names it, with and without
/// a stated material: a warning, and a refusal over two times the maximum. The table keeps
/// its own finding.
#[test]
fn a_typed_feed_over_the_maximum_chip_load_is_a_finding() {
    let mut d = Doc::new(&[("T", Tool { max_chip_load: Some(0.04), ..mill(10.0, 4, 10000.0, 1200.0) })]);
    d.add("2D Pocket", "T");
    assert!(d.chip().is_none());
    d.patch(json!({ "feed": 1600.0 }));
    assert!(d.chip().is_none(), "at the maximum");
    d.patch(json!({ "feed": 2000.0 }));
    let f = d.chip().expect("a finding without a material");
    assert!((f.factor - 1.25).abs() < 1e-9 && f.message.contains("is 0.0500 mm/tooth, over the maximum chip load 0.0400 that tool T states (x1.25)"), "{f:?}");
    assert_eq!((chip_pair::warnings(&d.w).len(), chip_pair::problems(&d.w).len()), (1, 0));
    d.patch(json!({ "feed": 3300.0 }));
    assert_eq!((chip_pair::warnings(&d.w).len(), chip_pair::problems(&d.w).len()), (0, 1), "over two times");
    d.edit("T", |t| t.max_chip_load = None);
    assert!(d.chip().is_none(), "no maximum, no material: as before");
    d.material(Some(STEEL));
    d.patch(json!({ "feed": 8000.0 }));
    let table = d.chip().map(|f| (f.factor, f.message)).expect("0.2 mm is over the table");
    assert!(table.0 > 1.1 && table.1.contains("the table allows"), "{table:?}");
    d.edit("T", |t| t.max_chip_load = Some(0.19));
    d.patch(json!({ "feed": 8000.0 }));
    assert_eq!(d.chip().map(|f| (f.factor, f.message)), Some(table), "0.2 is over 0.19 too: the worse one stands");
}

/// Somebody changed the numbers of an operation in the file: they stand, and nothing goes up
/// from them. A file that nobody changed says the same as before.
#[test]
fn the_numbers_of_a_file_stand() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 1200.0))]);
    d.add("2D Pocket", "T");
    assert_eq!(d.reopened(|_| {}).op(), d.op());
    d.patch(json!({ "spindle_rpm": 4000.0, "feed": 1200.0 }));
    assert_eq!(d.reopened(|_| {}).op(), d.op());
    for (speed, feed) in [(Some(1000.0), Some(300.0)), (Some(1000.0), None), (None, Some(300.0))] {
        let mut e = d.reopened(|op| {
            if let Some(v) = speed {
                op["spindle_rpm"] = json!(v);
            }
            if let Some(v) = feed {
                op["params"]["pocket"]["feed"] = json!(v);
            }
        });
        let stands = (Some(speed.unwrap_or(4000.0)), feed.unwrap_or(1200.0));
        e.material(Some(ALU));
        assert_eq!((e.op().spindle_rpm, e.feeds().0), stands, "a material without a row");
        e.edit("T", |t| t.shank_len += 1.0);
        e.edit("T", |t| t.diameter = 5.0);
        assert_eq!((e.op().spindle_rpm, e.feeds().0), stands, "a smaller tool");
    }
}

/// A limit holds a typed feed at the next change, and nothing takes it up again when the
/// limit goes. Another machine alone leaves it.
#[test]
fn a_limit_that_goes_raises_nothing() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 1200.0)), ("U", mill(10.0, 2, 4000.0, 1200.0))]);
    d.add("2D Pocket", "T");
    d.patch(json!({ "feed": 1000.0 }));
    d.machine(None, Some(400.0));
    assert_eq!(d.feeds().0, 1000.0, "another machine moves no number");
    d.take("U");
    assert_eq!(d.feeds().0, 400.0, "0.0625 mm for two teeth is F500: the axis holds 400");
    d.machine(None, None);
    d.take("T");
    assert_eq!(d.feeds().0, 400.0, "four teeth, and no more than what stands");
    d.edit("T", |t| (t.rpm, t.feed) = (1000.0, 300.0));
    assert_eq!(d.feeds().0, 250.0, "0.0625 mm for each tooth, as it was typed");
}

/// Generate takes the numbers that stand on the page, also after a machine that is loaded
/// between two runs moved what nobody typed.
#[test]
fn a_machine_between_two_generates_moves_what_the_page_shows() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 10000.0, 3000.0))]);
    d.machine(None, Some(1200.0));
    d.add("2D Pocket", "T");
    d.patch(json!({ "top_z": { "reference": "top_of_stock", "offset": 0.0 }, "bottom_z": { "reference": "top_of_stock", "offset": -5.0 } }));
    assert_eq!(d.feeds(), (1200.0, 300.0), "held to the machine");
    let run = |d: &mut Doc| d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op").expect("path"));
    run(&mut d);
    d.machine(None, Some(9000.0));
    assert_eq!((d.feeds(), d.op().stamp), ((3000.0, 750.0), None), "the path is out of date");
    run(&mut d);
    assert_eq!(d.feeds(), (3000.0, 750.0));
    let e = model::find_by_name(&d.w, "Op").expect("op");
    let top = model::toolpath_of(&d.w, &e).expect("path").path.moves.iter().filter_map(|m| m.feed).fold(0.0, f64::max);
    assert_eq!(top, 3000.0, "the path runs what the page shows");
}

/// A project of before, and a typed speed on another diameter: its surface speed stays, down.
#[test]
fn an_old_file_keeps_its_surface_speed_on_a_wider_tool() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 6000.0, 1200.0))]);
    d.add("2D Pocket", "T");
    d.patch(json!({ "spindle_rpm": 4000.0, "feed": 800.0 }));
    let mut d = d.reopened(|op| drop(op.remove("origins")));
    assert!(d.op().origins.is_empty());
    d.edit("T", |t| t.diameter = 20.0);
    assert_eq!((d.op().spindle_rpm, d.feeds().0), (Some(2000.0), 400.0));
    d.edit("T", |t| t.diameter = 5.0);
    assert_eq!((d.op().spindle_rpm, d.feeds().0), (Some(2000.0), 400.0), "a smaller one raises none");
}

struct Client(Server, i64);

impl Client {
    fn ok(&mut self, name: &str, args: Value) -> Value {
        self.1 += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": self.1, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = self.0.handle(&msg).expect("a response");
        assert!(reply["result"]["isError"] != json!(true), "{name}: {reply}");
        reply["result"]["structuredContent"].clone()
    }
}

/// An agent that names the speed and the feed of a tool gets these; one that names the speed
/// alone keeps the feed per tooth. What he names of a quick op and a hole pattern is his.
#[test]
fn an_agent_gets_the_numbers_that_it_names() {
    let mut c = Client(Server::new(), 0);
    c.ok("add_tool", json!({ "catalog": "EM-1000-4FL" }));
    let mut edit = |patch: Value| {
        let t = c.ok("edit_tool", json!({ "name": "EM-1000-4FL", "patch": patch }))["definition"].clone();
        (t["rpm"].as_f64().expect("rpm"), t["feed"].as_f64().expect("feed"))
    };
    assert_eq!(edit(json!({ "rpm": 4000.0, "feed": 800.0 })), (4000.0, 800.0));
    assert_eq!(edit(json!({ "rpm": 8000.0, "feed": 800.0 })), (8000.0, 800.0), "the feed that stood there, named");
    assert_eq!(edit(json!({ "rpm": 4000.0 })), (4000.0, 400.0), "the speed alone");
}

/// The shipped example projects are documents of before: no number of an operation
/// without a mark moves when the file opens or when another machine comes. A slower
/// tool takes its feeds down, and changes nothing else.
#[test]
fn an_edit_beside_an_operation_of_a_saved_document_only_takes_its_feeds_down() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let (mut todo, mut files) = (vec![root], Vec::new());
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(&dir).expect("examples").flatten() {
            let path = entry.path();
            if path.is_dir() {
                todo.push(path);
            } else if path.extension().is_some_and(|e| e == "camproj") {
                files.push(path);
            }
        }
    }
    let operations = |w: &World| -> Vec<(String, Operation)> {
        model::named_entities(w).into_iter().filter_map(|(n, e)| model::operation_of(w, &e).map(|op| (n, op))).collect()
    };
    let (mut seen, mut edits) = (0, 0);
    for file in &files {
        let (w, mut h) = (new_world(), History::default());
        let text = std::fs::read_to_string(file).expect("project");
        if camcraft_app::project::open(&w, &text).is_err() {
            continue; // Another test opens each example with the files beside it.
        }
        let before = operations(&w);
        seen += before.len();
        for (name, e) in model::named_entities(&w) {
            let Some(t) = model::tool_of(&w, &e) else { continue };
            let slower = Tool { rpm: (t.rpm * 0.5).round(), feed: (t.feed * 0.5).round(), ..t };
            if let Ok(cmd) = ChangeTool::new(&w, &name, slower) {
                h.execute(&w, cmd);
                edits += 1;
            }
        }
        let edited = operations(&w);
        for ((name, was), (_, now)) in before.iter().zip(&edited) {
            let feed = |op: &Operation| camcraft_app::cutting::feed_of(&op.params).unwrap_or(0.0);
            assert!(feed(now) <= feed(was) && now.spindle_rpm == was.spindle_rpm, "{}: {name}", file.display());
            let mut p = was.params.clone();
            if let (Some(f), Some(v)) = (camcraft_app::cutting::feed_mut(&mut p), camcraft_app::cutting::feed_of(&now.params)) {
                *f = v;
            }
            let steps = |p: &mut OpParams| camcraft_app::cutting_rows::steps_mut(p).0.copied();
            assert_eq!(steps(&mut p), steps(&mut now.params.clone()), "{}: {name}", file.display());
        }
        let axes = ["X", "Y", "Z"].map(|n| AxisLimits { name: n.into(), feed: Some(10.0), ..Default::default() }).to_vec();
        let slow = Machine { model: "M".into(), kind: Some("mill".into()), spindle_max: Some(100.0), axes, ..Default::default() };
        if let Ok(cmd) = LoadMachine::new(&w, "m.mch".into(), Some(slow)) {
            h.execute(&w, cmd);
        }
        let unmarked = |ops: Vec<(String, Operation)>| ops.into_iter().filter(|(_, op)| op.origins.is_empty()).collect::<Vec<_>>();
        assert_eq!(unmarked(operations(&w)), unmarked(edited), "{}: another machine", file.display());
    }
    eprintln!("{} projects, {seen} operations, {edits} tool edits", files.len());
    assert!(seen > 50 && edits > 50, "the examples were read: {seen} operations, {edits} edits");
}
