//! The feeds that are made from the cutting feed: one that nobody typed is its share of the
//! cutting feed that runs, also where the user typed that one, and never more than the tool
//! gives. Outside of the open page it goes down and does not come back. And pins of rules
//! beside it: a held row, a held speed on the page, another kind, the steps on the page.
//!
//! Gate map: covers app::operation (cut_feeds, landing, numbers, origins, feed_hold),
//! app::tool_change, app::commands (CreateOperation, EditOperationParams, ChangeOperationKind,
//! ApplyCuttingData, ChangeTool, SetWorkMaterial), app::mcp (add_operation, face_to_size).
//! Provenance: our own tests; the share is the plunge feed of our own start values.

use camcraft_app::commands::{AddTool, ApplyCuttingData, ChangeOperationKind, ChangeTool, CreateOperation, EditOperationLinks, EditOperationParams, GenerateOperation, History, LoadMachine, SetStock, SetStockMaterial, SetWorkMaterial};
use camcraft_app::cutting::feed_of;
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::operation::feed_hold::words;
use camcraft_app::operation::origins::{Number, Origin};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, feed_rating, seed_for_tool, seed_params};
use camcraft_app::plunge_feed::plunge_or_drill_feed;
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_change::on_page;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, project};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

const STEEL: Option<WorkMaterial> = Some(WorkMaterial::MildSteel);

fn shipped(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

fn mill(d: f64, z: u32, rpm: f64, feed: f64) -> Tool {
    Tool { diameter: d, flutes: Some(z), rpm, feed, flute_len: 3.0 * d, shank_d: d, cutting: Vec::new(), tool_material: Some(ToolMaterial::Carbide), ..shipped("EM-1000-4FL") }
}

fn ordinal(kind: &str) -> usize {
    KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind")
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

    /// The document with an operation as the app makes it.
    fn with(tool: Tool, kind: &str) -> Self {
        let mut d = Self::new(&[("T", tool)]);
        d.add(kind, None).expect("operation");
        d
    }

    fn add(&mut self, kind: &str, patch: Option<Value>) -> Result<(), String> {
        let mut p = seed_params(ordinal(kind));
        seed_for_tool(&self.w, &mut p, &self.tool("T"));
        let made = CreateOperation::with_params_patch(&self.w, "Op", "T", SrcRef::Stock, p, patch.as_ref()).map_err(|e| e.to_string())?;
        self.h.execute(&self.w, made);
        Ok(())
    }

    fn machine(&mut self, kind: &str, max: Option<f64>, xy: Option<f64>, z: Option<f64>) {
        let axis = |n: &str, feed| AxisLimits { name: n.into(), feed, ..Default::default() };
        let m = Machine { model: "M".into(), kind: Some(kind.into()), spindle_max: max, axes: vec![axis("X", xy), axis("Y", xy), axis("Z", z)], ..Default::default() };
        self.h.execute(&self.w, LoadMachine::new(&self.w, "m.mch".into(), Some(m)).expect("machine"));
    }

    fn material(&mut self, m: Option<WorkMaterial>) {
        self.h.execute(&self.w, SetStockMaterial::new(&self.w, m).expect("material"));
    }

    fn patch(&mut self, patch: Value) {
        self.h.execute(&self.w, EditOperationParams::with_params_patch(&self.w, "Op", &patch).expect("patch"));
    }

    fn edit(&mut self, edit: impl FnOnce(&mut Tool)) {
        let mut t = self.tool("T");
        edit(&mut t);
        self.h.execute(&self.w, ChangeTool::new(&self.w, "T", t).expect("tool edit"));
    }

    fn tool(&self, name: &str) -> Tool {
        model::find_by_name(&self.w, name).and_then(|e| model::tool_of(&self.w, &e)).expect("tool")
    }

    fn op(&self) -> Operation {
        model::find_by_name(&self.w, "Op").and_then(|e| model::operation_of(&self.w, &e)).expect("operation")
    }

    fn rpm(&self) -> f64 {
        let op = self.op();
        posting::posted_rpm_in(&self.w, &op, &self.tool(&op.tool))
    }

    fn feeds(&self) -> (f64, f64) {
        both(&self.op().params)
    }

    fn words(&self) -> String {
        words(&self.w, &self.op(), &self.tool("T")).unwrap_or_default()
    }
}

/// The cutting feed, and the feed straight down.
fn both(p: &OpParams) -> (f64, f64) {
    let feed = if let OpParams::Drill { feed, .. } = p { Some(*feed) } else { feed_of(p) };
    (feed.expect("a feed"), plunge_or_drill_feed(p).or(if let OpParams::Thread { plunge_feed, .. } = p { Some(*plunge_feed) } else { None }).expect("a plunge feed"))
}

/// The tool gives F3000 and F750 down. The plunge feed is a quarter of
/// the cutting feed that runs, rounded down, up and down; what was typed stays.
#[test]
fn the_plunge_feed_is_a_quarter_of_the_feed_that_runs() {
    let ten = || mill(10.0, 4, 5800.0, 3000.0);
    let mut d = Doc::with(ten(), "2D Pocket");
    assert_eq!(d.feeds(), (3000.0, 750.0));
    d.patch(json!({ "feed": 203.0 }));
    assert_eq!((d.feeds(), d.op().origins.of(Number::Plunge)), ((203.0, 50.0), Origin::Given), "a feed that is typed");
    d.h.undo(&d.w);
    assert_eq!(d.feeds(), (3000.0, 750.0), "one undo step");
    d.h.redo(&d.w);
    d.patch(json!({ "feed": 3000.0 }));
    assert_eq!(d.feeds(), (3000.0, 750.0), "it follows up too");
    // A plunge feed that the user states is his, also over the cutting feed.
    d.patch(json!({ "feed": 200.0, "plunge_feed": 400.0 }));
    assert_eq!(d.feeds(), (200.0, 400.0));
    d.patch(json!({ "feed": 100.0 }));
    assert_eq!(d.feeds(), (100.0, 400.0));
    // Over the feed of the tool: what the tool gives.
    let mut d = Doc::with(ten(), "2D Pocket");
    d.patch(json!({ "feed": 8000.0 }));
    assert_eq!(d.feeds(), (8000.0, 750.0));
    // A speed and a feed in one call, and a new operation that states its feed.
    d.patch(json!({ "spindle_rpm": 5000.0, "feed": 200.0 }));
    assert_eq!(d.feeds(), (200.0, 50.0));
    for (patch, down, origin) in [(json!({ "feed": 200.0 }), 50.0, Origin::Given), (json!({ "feed": 200.0, "plunge_feed": 750.0 }), 750.0, Origin::Typed), (json!({ "feed": 200.0, "spindle_rpm": 2000.0 }), 50.0, Origin::Given)] {
        let mut d = Doc::new(&[("T", ten())]);
        d.add("2D Pocket", Some(patch.clone())).expect("made");
        assert_eq!((d.feeds(), d.op().origins.of(Number::Plunge)), ((200.0, down), origin), "{patch}");
    }
    // The feed that a limit holds is the one that runs: the maximum chip load, an axis.
    assert_eq!(Doc::with(Tool { max_chip_load: Some(0.04), ..ten() }, "2D Pocket").feeds(), (928.0, 232.0));
    let mut d = Doc::new(&[("T", ten())]);
    d.machine("mill", None, Some(1651.0), Some(1000.0));
    d.add("2D Pocket", None).expect("made");
    assert_eq!(d.feeds(), (1651.0, 412.0));
    assert_eq!(d.words(), "tool feed 3000 mm/min held to the machine's 1651", "the plunge feed is not held by Z");
}

/// Each kind that states a feed: typed low, no feed that nobody typed is over its share. The
/// return over the cut floor of a Trochoidal slot is two times the cutting feed at most.
#[test]
fn no_feed_of_any_kind_is_over_its_share_of_a_typed_one() {
    let (mut milling, mut own) = (0, 0);
    for kind in KindInfo::ALL.iter().map(|k| k.label) {
        for tool in [mill(6.0, 4, 9500.0, 1800.0), shipped("BN-0600"), shipped("CM-0600-90"), shipped("DR-0600"), shipped("TM-0600-P125")] {
            let mut d = Doc::new(&[("T", tool)]);
            if d.add(kind, None).is_err() || EditOperationParams::with_params_patch(&d.w, "Op", &json!({ "feed": 101.0 })).is_err() {
                continue;
            }
            let (before, params) = (d.op().origins, d.op().params);
            if feed_of(&params).is_none() || before.of(Number::Plunge) != Origin::Given {
                continue;
            }
            d.patch(json!({ "feed": 101.0 }));
            let (feed, plunge) = d.feeds();
            assert_eq!(feed, 101.0, "{kind}");
            if matches!(params, OpParams::Thread { .. }) {
                assert_eq!(plunge, both(&params).1, "{kind}: the feed that the tool states");
                own += 1;
                continue;
            }
            assert_eq!(plunge, 25.0, "{kind}");
            if let OpParams::TrochoidalSlot { return_feed, .. } = d.op().params {
                assert_eq!(return_feed, 202.0);
            }
            milling += 1;
        }
    }
    assert!(milling >= 25 && own >= 1, "{milling} milling, {own} thread");
}

/// A return feed that the user types is his; one that he did not type follows a typed speed,
/// another tool and a new operation down, and starts at F2400 as before.
#[test]
fn the_return_feed_of_a_trochoidal_slot_follows_down() {
    let back = |d: &Doc| if let OpParams::TrochoidalSlot { return_feed, .. } = d.op().params { return_feed } else { panic!("a Trochoidal slot") };
    let mut d = Doc::with(mill(6.0, 4, 9500.0, 1800.0), "Trochoidal slot");
    assert_eq!((d.feeds(), back(&d)), ((1800.0, 450.0), 2400.0));
    d.patch(json!({ "spindle_rpm": 2000.0 }));
    assert_eq!((d.feeds(), back(&d)), ((378.0, 94.0), 756.0));
    d.patch(json!({ "spindle_rpm": 9500.0, "feed": 1800.0 }));
    assert_eq!(back(&d), 2400.0, "and up again");
    d.patch(json!({ "return_feed": 2000.0 }));
    d.patch(json!({ "feed": 100.0 }));
    assert_eq!(back(&d), 2000.0, "typed");
    assert_eq!(back(&Doc::with(mill(6.0, 4, 9500.0, 300.0), "Trochoidal slot")), 600.0);
    let mut d = Doc::new(&[("T", mill(6.0, 4, 9500.0, 1800.0)), ("U", mill(6.0, 4, 9500.0, 1000.0))]);
    d.machine("mill", None, Some(1500.0), None);
    d.add("Trochoidal slot", None).expect("made");
    assert_eq!((d.feeds().0, back(&d)), (1500.0, 1500.0), "held to the axes");
    d.machine("mill", None, None, None);
    let op = d.op();
    assert_eq!((d.feeds().0, back(&d)), (1800.0, 2400.0), "and no more");
    let tried = on_page(&d.w, &op, &Default::default(), &Operation { tool: "U".into(), ..op.clone() });
    let OpParams::TrochoidalSlot { feed, return_feed, .. } = tried.params else { panic!("a Trochoidal slot") };
    assert_eq!((feed, return_feed), (1000.0, 2000.0));
}

/// A Drill runs one feed, and a tap its pitch: the cutting feed gives no share of it.
#[test]
fn a_drill_and_a_tap_keep_their_own_feeds() {
    for tool in ["DR-0600", "TAP-M6"] {
        let mut d = Doc::with(shipped(tool), "Drill");
        let before = d.op().params;
        d.patch(json!({ "peck": 1.0 }));
        assert_eq!(both(&d.op().params), both(&before), "{tool}");
        d.patch(json!({ "feed": 50.0 }));
        assert_eq!(d.feeds().1, both(&before).1, "{tool}: the feed down is another number");
    }
}

/// The numbers of an agent that states a feed alone: a quick op on a profile, and Face to size,
/// which starts at F300 down at most, as before.
#[test]
fn an_agent_that_states_a_feed_gets_its_plunge_feed() {
    let mut s = camcraft_app::mcp::Server::new();
    let mut call = |name: &str, args: Value| s.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } })).expect("a response")["result"].clone();
    call("add_tool", json!({ "catalog": "EM-1000-4FL" }));
    call("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    let quick = call("add_quick_op", json!({ "tool": "EM-1000-4FL", "recipe": { "shape": "rectangle", "width": 30.0, "height": 20.0 }, "params": { "feed": 200.0 } }));
    assert_ne!(quick["isError"], json!(true), "{quick}");
    let job = call("get_job", json!({}))["structuredContent"].to_string();
    assert!(job.contains("\"plunge_feed\":50.0") && !job.contains("\"plunge_feed\":580.0"), "{job}");
    for (feed, want) in [(Some(200.0), 50.0), (None, 300.0), (Some(4000.0), 300.0)] {
        let mut args = json!({ "tool": "EM-1000-4FL", "stock": { "dx": 50.0, "dy": 50.0, "dz": 20.0 }, "top_z": 0.0, "final_z": -1.0, "stepdown": 0.5, "stepover": 5.0 });
        if let Some(f) = feed {
            args["feed"] = json!(f);
        }
        let made = call("face_to_size", args);
        assert_ne!(made["isError"], json!(true), "{made}");
        let name = made["structuredContent"]["operation"].clone();
        let job = call("get_job", json!({}))["structuredContent"].clone();
        let op = job["operations"].as_array().expect("operations").iter().find(|o| o["name"] == name).expect("the operation").to_string();
        assert!(op.contains(&format!("\"plunge_feed\":{want:.1}")), "{feed:?}: {op}");
    }
}

/// The words name the suggestion only where it raises a number that they list: with no
/// material there is none, and after "Use suggestion" the operation runs it.
#[test]
fn the_words_offer_the_suggestion_only_where_it_helps() {
    let mut d = Doc::with(mill(10.0, 4, 5800.0, 3000.0), "2D Pocket");
    d.patch(json!({ "feed": 100.0 }));
    assert_eq!(d.words(), "the tool gives feed 3000, plunge feed 750 mm/min (type it)");
    d.material(STEEL);
    let mut offered = 0;
    for speed in [None, Some(500.0), Some(9000.0)] {
        d.patch(json!({ "spindle_rpm": speed, "feed": 100.0 }));
        d.edit(|t| t.cutting = vec![CuttingRow::plain(STEEL, 9500.0, 3800.0)]);
        let (words, was) = (d.words(), (d.rpm(), d.feeds().0));
        assert!(words.ends_with("(type it or use the suggestion)"), "{speed:?}: {words}");
        d.h.execute(&d.w, ApplyCuttingData::new(&d.w, "Op").expect("the words offer it"));
        assert!(d.rpm() > was.0 || d.feeds().0 > was.1, "{was:?}");
        assert!(ApplyCuttingData::new(&d.w, "Op").is_err(), "it runs the suggestion");
        assert!(!d.words().contains("suggestion"), "{speed:?}: {}", d.words());
        offered += 1;
    }
    assert_eq!(offered, 3);
}

/// The general row of a file stands beside other running numbers. An edit of the running pair
/// goes in that row first, and the row is held from there, not from its numbers of before.
#[test]
fn a_held_row_counts_from_the_edit() {
    let d = Doc::with(mill(10.0, 4, 4500.0, 1700.0), "2D Pocket");
    let mut file: Value = serde_json::from_str(&project::save_text(&d.w).expect("save")).expect("json");
    let tool = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == json!("T")).expect("tool");
    tool["tool"]["cutting_data"] = json!([{ "material": "unknown", "rpm": 7000.0, "feed": 1600.0 }]);
    let w = new_world();
    project::open(&w, &file.to_string()).expect("open");
    let mut d = Doc { w, h: History::default() };
    d.machine("mill", Some(6000.0), None, None);
    d.edit(|t| (t.rpm, t.feed) = (8000.0, 100.0));
    let row = camcraft_app::cutting_rows::row_in(&d.tool("T"), None).expect("row");
    assert_eq!((row.rpm, row.feed), (6000.0, 75.0), "S8000 F100 at S6000");
}

/// The suggested speed of a shipped tool in steel. Another tool on the page runs its own speed:
/// nobody typed the one that stands.
#[test]
fn a_suggested_speed_gives_way_on_the_page() {
    let mut d = Doc::new(&[("T", shipped("EM-1000-4FL")), ("U", mill(6.0, 4, 9500.0, 1800.0))]);
    d.material(STEEL);
    d.add("2D Pocket", None).expect("made");
    let op = d.op();
    let marks = serde_json::to_value(op.origins.to_file()).expect("json");
    assert!(op.spindle_rpm == Some(5889.0) && marks["tool"].to_string().contains("speed"), "{marks}");
    let page = |tool: &str| on_page(&d.w, &op, &Default::default(), &Operation { tool: tool.into(), ..op.clone() });
    let tried = page("U");
    assert_eq!((tried.spindle_rpm, both(&tried.params)), (None, (1800.0, 450.0)));
    // The steps of the tool that is tried, and those of the first one again.
    let steps = |p: &OpParams| if let OpParams::Pocket { stepover, stepdown, .. } = p { (*stepover, *stepdown) } else { panic!("a pocket") };
    assert_eq!((steps(&op.params), steps(&tried.params), steps(&page("T").params)), ((5.0, 5.0), (3.0, 3.0), (5.0, 5.0)));
    assert_eq!(page("T").spindle_rpm, Some(5889.0));
}

/// The document's material comes and goes: the speed and the feeds go with it.
#[test]
fn the_material_of_the_document_is_followed_too() {
    let mut d = Doc::with(Tool { cutting: vec![CuttingRow::plain(STEEL, 1500.0, 120.0)], ..mill(10.0, 4, 5800.0, 3000.0) }, "2D Pocket");
    for (material, want) in [(STEEL, (1500.0, 120.0, 30.0)), (None, (5800.0, 3000.0, 750.0))] {
        d.h.execute(&d.w, SetWorkMaterial::new(&d.w, material).expect("material"));
        let (feed, plunge) = d.feeds();
        assert_eq!((d.rpm(), feed, plunge), want, "{material:?}");
    }
}

/// A 3D Finish follows slopes, so its cutting feed is held to the slowest axis, also where it
/// was a pocket with a higher one, and its plunge feed goes with it.
#[test]
fn another_kind_does_not_get_the_feed_of_the_one_before() {
    let mut seen = 0;
    for kind in ["Trace", "2D Contour", "Engrave", "2D Pocket"] {
        let mut d = Doc::new(&[("T", shipped("BN-1000"))]);
        if d.add(kind, None).is_err() {
            continue;
        }
        assert_eq!(d.feeds(), (1200.0, 300.0), "{kind}");
        d.machine("mill", None, None, Some(400.0));
        d.h.execute(&d.w, ChangeOperationKind::new(&d.w, "Op", ordinal("3D Finish")).expect("another kind"));
        assert_eq!(d.feeds(), (400.0, 100.0), "{kind}");
        seen += 1;
    }
    assert!(seen > 0, "no kind takes the ball");
}

/// A typed feed that a slower tool takes under 1 mm/min is still the user's, and the post
/// names it.
#[test]
fn a_feed_under_one_that_the_program_made_is_named() {
    let mut d = Doc::with(mill(10.0, 4, 4000.0, 1200.0), "2D Pocket");
    let plane = |offset: f64| json!({ "reference": "top_of_stock", "offset": offset });
    d.patch(json!({ "plunge_feed": 3.0, "top_z": plane(0.0), "bottom_z": plane(-3.0) }));
    d.edit(|t| t.rpm = 1000.0);
    assert_eq!((d.feeds().1, d.op().origins.of(Number::Plunge)), (0.75, Origin::Typed));
    d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op").expect("a path"));
    assert!(feed_rating::problems(&d.w).iter().any(|p| p.contains("under the 1 mm/min")), "{:?}", feed_rating::problems(&d.w));
}

/// The maximum of a lathe's spindle says nothing of a milling operation that it does not run.
#[test]
fn a_machine_that_does_not_run_the_operation_limits_nothing() {
    let mut d = Doc::with(mill(10.0, 4, 4000.0, 1200.0), "2D Pocket");
    d.patch(json!({ "spindle_rpm": 3000.0, "feed": 900.0 }));
    d.machine("lathe", Some(1000.0), Some(100.0), Some(100.0));
    d.material(STEEL);
    assert_eq!((d.rpm(), d.feeds().0), (3000.0, 900.0));
    d.h.execute(&d.w, AddTool::new(&d.w, "U", mill(10.0, 4, 4000.0, 1200.0)).expect("tool"));
    d.edit(|t| t.diameter = 10.1);
    assert_eq!((d.rpm(), d.feeds().0), (2970.0, 891.0), "the same surface speed and feed per tooth");
    assert!(EditOperationLinks::new(&d.w, "Op", Some("U"), None).is_ok());
}
