//! What a typed number was typed for is kept beside it and is never worked out again from a
//! lowered number; a mark of the file proves nothing by itself; no program has a feed under
//! 1 mm/min; the numbers of "Use suggestion" follow the material.
//!
//! Gate map: covers app::operation (landing, origins, origins_file, feed_rating,
//! shipped_start), app::commands (follow, PasteOperation, ApplyCuttingData), app::project.
//! Provenance: our own tests; F = fz z n of any machining handbook.

use camcraft_app::commands::{AddTool, ApplyCuttingData, ChangeTool, CreateOperation, CreateSetup, EditOperationLinks, EditOperationParams, GenerateOperation, History, PasteOperation, SelectPost, SetStock, SetStockMaterial, remember};
use camcraft_app::operation::origins::{Number, Origin};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, recipe, seed_for_tool, seed_params};
use camcraft_app::schema::{Operation, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_change::{Typed, on_page};
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::units::Unit;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, project};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

const STEEL: Option<WorkMaterial> = Some(WorkMaterial::MildSteel);
const ALU: Option<WorkMaterial> = Some(WorkMaterial::Aluminium6061);

fn mill(d: f64, z: u32, rpm: f64, feed: f64) -> Tool {
    let t = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    Tool { diameter: d, flutes: Some(z), rpm, feed, flute_len: 3.0 * d, shank_d: d, cutting: Vec::new(), tool_material: Some(ToolMaterial::Carbide), ..t }
}

struct Doc {
    w: World,
    h: History,
}

impl Doc {
    fn new(tools: &[(&str, Tool)], kind: &str) -> Self {
        let mut d = Self { w: new_world(), h: History::default() };
        for (n, t) in tools {
            d.h.execute(&d.w, AddTool::new(&d.w, n, t.clone()).expect("tool"));
        }
        d.h.execute(&d.w, CreateSetup::new(&d.w, None, None).expect("setup"));
        d.h.execute(&d.w, SetStock::new(&d.w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
        seed_for_tool(&d.w, &mut p, &tools[0].1);
        d.h.execute(&d.w, CreateOperation::new(&d.w, "Op", tools[0].0, SrcRef::Stock, p).expect("operation"));
        d
    }

    fn patch(&mut self, patch: Value) {
        self.h.execute(&self.w, EditOperationParams::with_params_patch(&self.w, "Op", &patch).expect("patch"));
    }

    fn material(&mut self, m: Option<WorkMaterial>) {
        self.h.execute(&self.w, SetStockMaterial::new(&self.w, m).expect("material"));
    }

    fn take(&mut self, tool: &str) {
        self.h.execute(&self.w, EditOperationLinks::new(&self.w, "Op", Some(tool), None).expect("tool"));
    }

    fn edit(&mut self, name: &str, edit: impl FnOnce(&mut Tool)) {
        let mut t = self.tool(name);
        edit(&mut t);
        self.h.execute(&self.w, ChangeTool::new(&self.w, name, t).expect("tool edit"));
    }

    fn tool(&self, name: &str) -> Tool {
        model::find_by_name(&self.w, name).and_then(|e| model::tool_of(&self.w, &e)).expect("tool")
    }

    fn named(&self, name: &str) -> Operation {
        model::find_by_name(&self.w, name).and_then(|e| model::operation_of(&self.w, &e)).expect("operation")
    }

    /// The speed that posts, the cutting feed and the plunge feed.
    fn runs(&self, name: &str) -> (f64, f64, f64) {
        let op = self.named(name);
        let (OpParams::Pocket { feed, plunge_feed, .. } | OpParams::Contour { feed, plunge_feed, .. }) = op.params else { panic!("a pocket or a contour") };
        (posting::posted_rpm_in(&self.w, &op, &self.tool(&op.tool)), feed, plunge_feed)
    }

    fn reopened(&self, edit: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Self {
        let mut file: Value = serde_json::from_str(&project::save_text(&self.w).expect("save")).expect("json");
        edit(file["entities"].as_array_mut().expect("entities").iter_mut().find_map(|e| e.get_mut("operation").and_then(Value::as_object_mut)).expect("operation"));
        let w = new_world();
        project::open(&w, &file.to_string()).expect("open");
        Self { w, h: History::default() }
    }
}

/// F20 at S4000, S100 and S8000: F0.5 is what the chip gives at S100, and it is no number to
/// count from. Nothing goes up, the mark stays, and the post asks for a feed.
#[test]
fn a_typed_feed_that_got_tiny_is_still_the_users() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 3000.0))], "2D Pocket");
    d.patch(json!({ "feed": 20.0, "top_z": { "reference": "top_of_stock", "offset": 0.0 }, "bottom_z": { "reference": "top_of_stock", "offset": -1.0 } }));
    for rpm in [100.0, 8000.0, 4000.0] {
        d.patch(json!({ "spindle_rpm": rpm }));
        assert!(d.runs("Op").1 <= 0.5, "S{rpm}: {:?}", d.runs("Op"));
        assert_eq!(d.named("Op").origins.of(Number::Feed), Origin::Typed);
        let said = program(&mut d).expect_err("no post");
        assert!(said.contains("Op: feed 0.5") && said.contains("is under the 1 mm/min") && said.contains("type a higher feed"), "{said}");
    }
    d.patch(json!({ "feed": 20.0 }));
    assert!(d.runs("Op").1 == 20.0 && program(&mut d).is_ok_and(|words| words.iter().any(|w| w == "F20.")));
}

/// The copy knows the four teeth that its feed was typed for.
#[test]
fn a_copy_keeps_the_teeth_that_its_feed_was_typed_for() {
    for teeth_now in [2, 1] {
        let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 3000.0))], "2D Pocket");
        d.patch(json!({ "feed": 400.0 }));
        let copy = remember(&d.w, &d.named("Op"));
        d.edit("T", |t| t.flutes = Some(teeth_now));
        d.h.execute(&d.w, PasteOperation::new(&d.w, "Copy", copy, Vec::new()).expect("paste"));
        let want = 100.0 * f64::from(teeth_now);
        assert_eq!((d.runs("Op").1, d.runs("Copy").1), (want, want));
    }
}

/// Each typed feed has its own: F800 of S4000 and a plunge feed of S8000, at S4000 again.
#[test]
fn each_typed_feed_counts_from_its_own_moment() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 3000.0))], "2D Pocket");
    d.patch(json!({ "feed": 800.0 }));
    d.patch(json!({ "spindle_rpm": 8000.0 }));
    d.patch(json!({ "plunge_feed": 100.0 }));
    d.patch(json!({ "spindle_rpm": 4000.0 }));
    assert_eq!(d.runs("Op"), (4000.0, 800.0, 50.0));
}

/// A typed speed too: a small cutter between two of 10 mm takes nothing of it.
#[test]
fn a_typed_speed_counts_from_its_own_diameter() {
    let mut d = Doc::new(&[("T10", mill(10.0, 4, 9000.0, 3000.0)), ("T5", mill(5.0, 4, 9000.0, 900.0)), ("T20", mill(20.0, 4, 9000.0, 3000.0))], "2D Pocket");
    d.patch(json!({ "spindle_rpm": 4000.0 }));
    for (tool, rpm) in [("T5", 4000.0), ("T10", 4000.0), ("T20", 2000.0), ("T10", 2000.0), ("T20", 2000.0)] {
        d.take(tool);
        assert_eq!(d.runs("Op").0, rpm, "{tool}");
        d = d.reopened(|_| {});
    }
}

/// Somebody marks his own speed and depth as the tool's in the file. They stay his.
#[test]
fn a_mark_of_the_file_proves_nothing() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 8000.0, 3000.0)), ("B", mill(10.0, 4, 8000.0, 3000.0))], "2D Pocket");
    d.patch(json!({ "spindle_rpm": 1000.0, "feed": 200.0 }));
    let e = d.reopened(|op| op["origins"]["tool"].as_array_mut().expect("marks").push(json!("speed")));
    let op = e.named("Op");
    let tried = on_page(&e.w, &op, &Typed::default(), &Operation { tool: "B".into(), ..op.clone() });
    assert_eq!(tried.spindle_rpm, Some(1000.0), "the page");
    let mut e = e;
    e.take("B");
    assert_eq!(e.runs("Op").0, 1000.0, "the command");

    let mut d = Doc::new(&[("T", mill(10.0, 4, 8000.0, 3000.0))], "2D Pocket");
    let OpParams::Pocket { stepdown: before, .. } = d.named("Op").params else { panic!("a pocket") };
    assert!(before > 1.0);
    d = d.reopened(|op| op["params"]["pocket"]["stepdown"] = json!(1.0));
    d.edit("T", |t| t.feed = 2500.0);
    let OpParams::Pocket { stepdown, .. } = d.named("Op").params else { panic!("a pocket") };
    assert_eq!(stepdown, 1.0);
}

/// The F words of the program, or what the post refuses.
fn program(d: &mut Doc) -> Result<Vec<String>, String> {
    d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op").map_err(|e| e.to_string())?);
    let text = posting::post_setup_unwritten(&d.w).map_err(|e| e.to_string())?.program;
    let words = text.split(['\n', ' ']).filter(|w| w.starts_with('F') && w[1..].starts_with(|c: char| c.is_ascii_digit() || c == '.'));
    Ok(words.map(str::to_owned).collect())
}

/// Each feed that a slower speed takes under what the post can write is refused by name; no
/// program has an F0, in mm and in inch.
#[test]
fn no_feed_reaches_the_program_as_zero() {
    let mut refused = 0;
    for unit in [Unit::Millimeters, Unit::Inches] {
        for (patch, name) in [
            (json!({ "feed": 3.0 }), "feed"),
            (json!({ "plunge_feed": 3.0 }), "plunge feed"),
            (json!({ "finish_feed": 3.0 }), "finish feed"),
            (json!({ "links": { "approach": { "ramp_feed": 3.0 } } }), "ramp entry feed"),
            (json!({ "links": { "approach": { "plunge_feed": 3.0 } } }), "entry plunge feed"),
        ] {
            for rpm in [2000.0, 400.0, 1300.0] {
                let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 1200.0))], "2D Contour");
                camcraft_app::units::set(&d.w, unit);
                d.h.execute(&d.w, SelectPost::new(&d.w, PostRef::Named("Fanuc".into())).expect("post"));
                d.patch(json!({ "top_z": { "reference": "top_of_stock", "offset": 0.0 }, "bottom_z": { "reference": "top_of_stock", "offset": -3.0 }, "finish": { "allowance": 0.2, "passes": 1 } }));
                d.patch(json!({ "plunge_feed": 300.0 }));
                d.patch(patch.clone());
                d.patch(json!({ "spindle_rpm": rpm }));
                match program(&mut d) {
                    Ok(words) => {
                        assert!(rpm > 1300.0, "{name} at S{rpm}: {words:?}");
                        let zero = words.iter().filter(|w| w[1..].trim_end_matches('.').parse::<f64>().is_ok_and(|f| f == 0.0)).count();
                        assert_eq!(zero, 0, "{name} at S{rpm}: {words:?}");
                    }
                    Err(why) => {
                        assert!(rpm < 1333.0 && why.contains(&format!("{name} ")) && why.contains("under the 1 mm/min"), "{name} at S{rpm}: {why}");
                        refused += 1;
                    }
                }
            }
        }
    }
    assert_eq!(refused, 20);
}

/// The numbers of "Use suggestion" were not typed: with another material the operation takes
/// the values of its tool, and without them its general values and the warning.
#[test]
fn a_suggestion_follows_the_material() {
    let row = CuttingRow::plain(ALU, 8000.0, 2400.0);
    for (rows, alu) in [(vec![row], (8000.0, 2400.0, 600.0)), (Vec::new(), (5800.0, 2000.0, 500.0))] {
        let general = rows.is_empty();
        let mut d = Doc::new(&[("T", Tool { cutting: rows, ..mill(10.0, 4, 5800.0, 2000.0) })], "2D Pocket");
        d.material(STEEL);
        d.h.execute(&d.w, ApplyCuttingData::own(&d.w, "Op").expect("suggestion"));
        let steel = d.runs("Op");
        assert_eq!(steel, (5889.0, 1413.0, 353.0));
        assert_eq!(recipe::line(&d.w, &d.named("Op"), &d.tool("T")).as_deref(), Some("Mild steel \u{b7} suggested values"));
        // An edit of the tool beside it makes the suggestion again.
        d.edit("T", |t| t.shank_len += 5.0);
        assert_eq!(d.runs("Op"), steel);
        d = d.reopened(|_| {});
        d.material(ALU);
        assert_eq!(d.runs("Op"), alu);
        assert_eq!(recipe::missing(&d.w, &d.named("Op"), &d.tool("T")).is_some(), general);
    }
    // Taken in place of the values that the tool has: it stays until those are others.
    let steel = CuttingRow::plain(STEEL, 1500.0, 120.0);
    let mut d = Doc::new(&[("T", Tool { cutting: vec![steel], ..mill(10.0, 4, 5800.0, 2000.0) })], "2D Pocket");
    d.material(STEEL);
    assert_eq!(d.runs("Op"), (1500.0, 120.0, 30.0));
    d.h.execute(&d.w, ApplyCuttingData::own(&d.w, "Op").expect("suggestion"));
    d.edit("T", |t| t.feed = 1900.0);
    assert_eq!(d.runs("Op"), (5889.0, 1413.0, 353.0));
    d.edit("T", |t| t.cutting[0].feed = 160.0);
    assert_eq!(d.runs("Op"), (1500.0, 160.0, 40.0));
    d.material(ALU);
    assert_eq!(d.runs("Op").0, 5800.0);
    // One that was changed by hand in the file is the user's.
    let mut d = Doc::new(&[("T", mill(10.0, 4, 5800.0, 2000.0))], "2D Pocket");
    d.material(STEEL);
    d.h.execute(&d.w, ApplyCuttingData::own(&d.w, "Op").expect("suggestion"));
    let mut e = d.reopened(|op| op["params"]["pocket"]["feed"] = json!(400.0));
    e.material(ALU);
    assert!(e.runs("Op").1 <= 400.0, "{:?}", e.runs("Op"));
}

/// The suggested feed of an adaptive cut has the raise for its thin chip, and it is the
/// suggestion all the same.
#[test]
fn a_raised_suggestion_follows_too() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 5800.0, 2000.0))], "2D Adaptive");
    d.material(STEEL);
    d.h.execute(&d.w, ApplyCuttingData::own(&d.w, "Op").expect("suggestion"));
    let feed = |d: &Doc| camcraft_app::cutting::feed_of(&d.named("Op").params);
    assert!(feed(&d) > Some(1413.0), "{:?}", feed(&d));
    d.material(ALU);
    assert_eq!((d.named("Op").spindle_rpm, feed(&d)), (None, Some(2000.0)));
}

/// A speed that is typed beside a suggestion takes the feed for each tooth of the suggestion,
/// not that of the general values. A second click has nothing to do.
#[test]
fn a_speed_beside_a_suggestion_keeps_its_chip() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 5800.0, 2000.0))], "2D Pocket");
    d.material(STEEL);
    for door in [ApplyCuttingData::own, ApplyCuttingData::new] {
        d.patch(json!({ "spindle_rpm": 4000.0 }));
        let first = door(&d.w, "Op").expect("suggestion");
        d.h.execute(&d.w, first);
        assert!(ApplyCuttingData::own(&d.w, "Op").is_err() && ApplyCuttingData::new(&d.w, "Op").is_err());
        assert!(d.tool("T").cutting.is_empty(), "the tool keeps its values");
        assert_eq!(d.runs("Op"), (5889.0, 1413.0, 353.0));
    }
    d.patch(json!({ "spindle_rpm": 2000.0 }));
    assert_eq!(d.runs("Op"), (2000.0, 479.0, 119.0), "0.060 mm for each tooth");
}

/// A move of the path can be slower than each feed that the operation states: a share of the
/// feed, or an arc at the tool centre.
#[test]
fn a_small_feed_of_one_move_is_refused_too() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 1200.0))], "2D Pocket");
    d.patch(json!({ "top_z": { "reference": "top_of_stock", "offset": 0.0 }, "bottom_z": { "reference": "top_of_stock", "offset": -1.0 } }));
    assert!(program(&mut d).is_ok());
    let e = model::find_by_name(&d.w, "Op").expect("operation");
    let mut path = model::toolpath_of(&d.w, &e).expect("a path");
    let slow = path.path.moves.iter_mut().filter_map(|m| m.feed.as_mut()).next_back().expect("a feed");
    *slow = 0.4;
    e.entity_view(&d.w).set(path);
    let said = posting::post_setup_unwritten(&d.w).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(said.contains("Op: the feed of a move 0.4") && said.contains("under the 1 mm/min"), "{said}");
}
