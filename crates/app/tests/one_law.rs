//! One law for the cutting numbers of an operation: whatever changes its
//! tool, its material, its setup or its speed, each number that nobody typed
//! is what one row of the tool gives at the speed that holds, and a typed one
//! stays. The seven faults of the second read of 23 Dec, then random chains of
//! every door.
//!
//! Gate map: covers app::cutting_law, app::commands (History, SetStockMaterial,
//! SetWorkMaterial, EditOperationLinks, EditOperationPage, EditOperationParams,
//! PasteOperation, SetOperationSetup, ChangeTool, ApplyCuttingData),
//! app::operation::origins.
//! Provenance: our own tests over our own commands.

use camcraft_app::commands::{AddTool, ApplyCuttingData, CreateOperation, EditOperationLinks, EditOperationParams, History, PasteOperation, SetStock, SetStockMaterial};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, project};
use flecs_ecs::prelude::World;

const STEEL: Option<WorkMaterial> = Some(WorkMaterial::MildSteel);
const BRASS: Option<WorkMaterial> = Some(WorkMaterial::Brass);

fn row(material: Option<WorkMaterial>, rpm: f64, feed: f64) -> CuttingRow {
    CuttingRow::plain(material, rpm, feed)
}

fn shipped(name: &str, rows: &[CuttingRow]) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
    Tool { cutting: rows.to_vec(), ..base }
}

fn mill(rows: &[CuttingRow]) -> Tool {
    Tool { tool_material: None, flutes: Some(4), ..shipped("EM-0600-4FL", rows) }
}

fn doc(tools: &[(&str, Tool)], material: Option<WorkMaterial>) -> (World, History) {
    let (w, mut h) = (new_world(), History::default());
    for (n, t) in tools {
        h.execute(&w, AddTool::new(&w, n, t.clone()).expect("tool"));
    }
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    if material.is_some() {
        h.execute(&w, SetStockMaterial::new(&w, material).expect("material"));
    }
    (w, h)
}

fn op(w: &World, name: &str) -> Operation {
    model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).expect("op")
}

fn tool(w: &World, name: &str) -> Tool {
    model::find_by_name(w, name).and_then(|e| model::tool_of(w, &e)).expect("tool")
}

fn add(w: &World, h: &mut History, kind: &str, name: &str, tool_name: &str) {
    let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
    seed_for_tool(w, &mut p, &tool(w, tool_name));
    h.execute(w, CreateOperation::new(w, name, tool_name, SrcRef::Stock, p).expect("op"));
}

fn feeds_mut(p: &mut OpParams) -> (&mut f64, &mut f64) {
    match p {
        OpParams::Face { feed, plunge_feed, .. } | OpParams::Pocket { feed, plunge_feed, .. } | OpParams::Drill { feed, plunge_feed, .. } => (feed, plunge_feed),
        OpParams::SlotUndercut(p) => (&mut p.feed, &mut p.plunge_feed),
        _ => panic!("a kind of these tests"),
    }
}

/// (posted S, F, plunge F).
fn cut(w: &World, name: &str) -> (f64, f64, f64) {
    let mut o = op(w, name);
    let s = camcraft_app::posting::posted_rpm_in(w, &o, &tool(w, &o.tool));
    let (f, p) = feeds_mut(&mut o.params);
    (s, *f, *p)
}

fn type_feed(w: &World, h: &mut History, name: &str, feed: f64) {
    let mut p = op(w, name).params;
    *feeds_mut(&mut p).0 = feed;
    h.execute(w, EditOperationParams::new(w, name, p).expect("typed"));
}

/// 1: a copy from brass, pasted under steel, posted F2400 at S1500.
#[test]
fn a_paste_under_another_material_takes_its_row() {
    let (w, mut h) = doc(&[("T", mill(&[row(BRASS, 12000.0, 2400.0), row(STEEL, 1500.0, 120.0)]))], BRASS);
    add(&w, &mut h, "Face", "A", "T");
    let copied = op(&w, "A");
    h.execute(&w, SetStockMaterial::new(&w, STEEL).expect("steel"));
    h.execute(&w, PasteOperation::new(&w, "B", copied, Vec::new()).expect("paste"));
    assert_eq!((cut(&w, "A"), cut(&w, "B")), ((1500.0, 120.0, 30.0), (1500.0, 120.0, 30.0)));
}

/// 2: both rows have 0.05 per tooth, so nothing moved, and the stored F2400
/// stayed at the typed S1500: eight times the chip.
#[test]
fn an_automatic_feed_is_compared_with_what_is_stored() {
    let (w, mut h) = doc(&[("T", mill(&[row(BRASS, 12000.0, 2400.0), row(STEEL, 3000.0, 600.0)]))], BRASS);
    add(&w, &mut h, "2D Pocket", "A", "T");
    h.execute(&w, EditOperationParams::with_spindle_rpm(&w, "A", Some(1500.0)).expect("speed"));
    h.execute(&w, SetStockMaterial::new(&w, STEEL).expect("steel"));
    assert_eq!(cut(&w, "A"), (1500.0, 300.0, 75.0));
}

/// 3: the typed cut feed is the next row's, so the plunge feed was not made.
#[test]
fn a_plunge_feed_is_calculated_when_the_cut_feed_matches_already() {
    let (w, mut h) = doc(&[("T", mill(&[row(BRASS, 12000.0, 2400.0), row(STEEL, 1500.0, 120.0)]))], BRASS);
    add(&w, &mut h, "Face", "A", "T");
    type_feed(&w, &mut h, "A", 120.0);
    assert_eq!(cut(&w, "A"), (12000.0, 120.0, 600.0));
    h.execute(&w, SetStockMaterial::new(&w, STEEL).expect("steel"));
    assert_eq!(cut(&w, "A"), (1500.0, 120.0, 30.0));
}

/// 4: a file of before with a Face lowered from F1800 to F1200, which is also
/// the start value of a Face.
#[test]
fn an_old_face_keeps_a_lowered_feed_and_says_so() {
    let (w, mut h) = doc(&[("T", mill(&[row(STEEL, 9000.0, 1800.0), row(BRASS, 12000.0, 2400.0)]))], STEEL);
    add(&w, &mut h, "Face", "A", "T");
    type_feed(&w, &mut h, "A", 1200.0);
    let mut file: serde_json::Value = serde_json::from_str(&project::save_text(&w).expect("save")).expect("json");
    for e in file["entities"].as_array_mut().expect("entities") {
        if let Some(o) = e.get_mut("operation").and_then(|o| o.as_object_mut()) {
            o.remove("origins");
        }
    }
    let old = new_world();
    project::open(&old, &file.to_string()).expect("open");
    let cmd = SetStockMaterial::new(&old, BRASS).expect("brass");
    assert!(cmd.kept().iter().any(|(_, words)| words.contains("F1200 kept")), "{:?}", cmd.kept());
    History::default().execute(&old, cmd);
    assert_eq!(cut(&old, "A").1, 1200.0);
}

/// 6: a typed speed is a typed Vc on a keyseat cutter too.
#[test]
fn a_slot_undercut_keeps_its_surface_speed_on_another_cutter() {
    let base = catalog().into_iter().map(|(_, t)| t).find(|t| t.kind == camcraft_app::tools::ToolKind::Keyseat).expect("a keyseat cutter");
    let of = |d: f64| Tool { diameter: d, cutting: Vec::new(), ..base.clone() };
    let (w, mut h) = doc(&[("K", of(base.diameter)), ("L", of(base.diameter * 1.25))], None);
    add(&w, &mut h, "Slot Undercut", "A", "K");
    type_feed(&w, &mut h, "A", 200.0);
    h.execute(&w, EditOperationParams::with_spindle_rpm(&w, "A", Some(1000.0)).expect("speed"));
    h.execute(&w, EditOperationLinks::new(&w, "A", Some("L"), None).expect("the other cutter"));
    let now = cut(&w, "A");
    assert_eq!((now.0, now.1), (800.0, 160.0), "the same Vc and the same feed per tooth");
}

/// 7: a suggestion saved in the tool gives every automatic user of that row
/// its speed and its feed; a user in another material keeps its own.
#[test]
fn a_suggestion_in_the_tool_moves_the_pair_of_every_user() {
    // The user's own tool: a shipped one has the suggestion already.
    let t = Tool { tool_material: Some(ToolMaterial::Carbide), feed: 1700.0, ..mill(&[]) };
    let (w, mut h) = doc(&[("T", t)], STEEL);
    add(&w, &mut h, "2D Pocket", "A", "T");
    add(&w, &mut h, "2D Pocket", "B", "T");
    let s = camcraft_app::cutting::suggest(&w, "A").expect("a suggestion");
    assert_ne!((s.rpm, s.feed), (cut(&w, "B").0, cut(&w, "B").1), "else this proves nothing");
    let before = project::save_text(&w).expect("save");
    h.execute(&w, ApplyCuttingData::in_tool(&w, "A").expect("save in the tool"));
    for name in ["A", "B"] {
        assert_eq!((cut(&w, name).0, cut(&w, name).1), (s.rpm, s.feed), "{name}");
    }
    h.undo(&w);
    assert_eq!(project::save_text(&w).expect("save"), before, "one undo step, exactly");
}

/// Owner, 23 Dec: a shipped tool without a row for the stock's material takes
/// the suggestion, S and F and plunge together, into the operation; the tool
/// stays. A tool of the user's own, a tool or a stock without a stated
/// material, take the general values. A saved row takes over.
#[test]
fn a_shipped_tool_without_a_row_takes_the_suggestion() {
    let ship = shipped("EM-1000-4FL", &[]);
    let drill = |tm| Tool { tool_material: tm, ..shipped("DR-1000", &[]) };
    let own = Tool { feed: ship.feed - 100.0, ..ship.clone() };
    let (hss, general) = (Some(ToolMaterial::Hss), |t: &Tool| (t.rpm, t.feed));
    let (w, mut h) = doc(&[("Ship", ship.clone()), ("Own", own.clone()), ("Hss", drill(hss)), ("Bare", drill(None))], STEEL);
    for (kind, t) in [("Face", "Ship"), ("2D Pocket", "Ship"), ("2D Pocket", "Own"), ("Drill", "Hss"), ("Drill", "Bare")] {
        let name = format!("{kind} {t}");
        add(&w, &mut h, kind, &name, t);
        let now = cut(&w, &name);
        eprintln!("{name}: S{} F{} plunge F{}", now.0, now.1, now.2);
        let want = if matches!(t, "Ship" | "Hss") {
            let s = camcraft_app::cutting::suggest(&w, &name).expect("a suggestion");
            assert!(op(&w, &name).origins.speed_given(), "{name}");
            (s.rpm, s.feed)
        } else {
            assert_eq!(op(&w, &name).spindle_rpm, None, "{name}");
            general(&tool(&w, t))
        };
        assert_eq!((now.0, now.1), want, "{name}");
        let plunge = if kind == "Drill" { want.1 } else { (want.1 * 0.25).round() };
        assert_eq!(now.2, plunge, "{name}");
    }
    assert_eq!((tool(&w, "Ship"), tool(&w, "Hss")), (ship.clone(), drill(hss)), "never into the tool");
    // Its own row takes over, and the operation has no speed of its own.
    let mut t = ship.clone();
    t.cutting = vec![row(STEEL, 2000.0, 320.0)];
    h.execute(&w, camcraft_app::commands::ChangeTool::new(&w, "Ship", t).expect("a row"));
    assert_eq!((cut(&w, "Face Ship"), op(&w, "Face Ship").spindle_rpm), ((2000.0, 320.0, 80.0), None));
    // Another material still has the suggestion.
    h.execute(&w, SetStockMaterial::new(&w, BRASS).expect("brass"));
    let s = camcraft_app::cutting::suggest(&w, "Face Ship").expect("a suggestion");
    assert_eq!((cut(&w, "Face Ship").0, cut(&w, "Face Ship").1), (s.rpm, s.feed));
}

/// A project of before runs the general values. Nothing moves when it opens or
/// when a path is generated; the next door is the material.
#[test]
fn an_old_project_keeps_its_numbers_until_a_door() {
    use camcraft_app::commands::{GenerateOperation, SetWorkMaterial};
    let ship = shipped("EM-1000-4FL", &[]);
    let (w, mut h) = doc(&[("Ship", ship.clone())], None);
    add(&w, &mut h, "Face", "A", "Ship");
    // As before: steel stated, the operation at the general values.
    let mut file: serde_json::Value = serde_json::from_str(&project::save_text(&w).expect("save")).expect("json");
    for origins in [true, false] {
        for e in file["entities"].as_array_mut().expect("entities") {
            if let Some(o) = e.get_mut("operation").and_then(|o| o.as_object_mut())
                && !origins
            {
                o.remove("origins");
            }
        }
        let old = new_world();
        project::open(&old, &file.to_string()).expect("open");
        camcraft_app::stock_material::land(&old, "Stock", STEEL);
        let mut h = History::default();
        let was = (ship.rpm, ship.feed);
        assert_eq!((cut(&old, "A").0, cut(&old, "A").1), was);
        h.execute(&old, GenerateOperation::new(&old, "A").expect("generate"));
        assert_eq!((cut(&old, "A").0, cut(&old, "A").1), was, "Regenerate changes no number");
        h.execute(&old, SetWorkMaterial::new(&old, BRASS).expect("the document's: the stock has its own"));
        assert_eq!((cut(&old, "A").0, cut(&old, "A").1), was, "no door of this operation");
        h.execute(&old, SetStockMaterial::new(&old, BRASS).expect("brass"));
        let s = camcraft_app::cutting::suggest(&old, "A").expect("a suggestion");
        assert_eq!((cut(&old, "A").0, cut(&old, "A").1), (s.rpm, s.feed), "a door (origins in the file: {origins})");
    }
}

/// Third read, F1: "Save in the tool" shows a speed and a cut feed. A typed
/// plunge feed is a limit that the user did not give up.
#[test]
fn a_saved_suggestion_leaves_a_typed_plunge_feed() {
    use camcraft_app::operation::origins::{Number, Origin};
    let own = Tool { feed: 1700.0, tool_material: Some(ToolMaterial::Carbide), ..shipped("EM-1000-4FL", &[]) };
    for mcp in [false, true] {
        let (w, mut h) = doc(&[("T", own.clone())], STEEL);
        add(&w, &mut h, "Face", "A", "T");
        h.execute(&w, EditOperationParams::with_params_patch(&w, "A", &serde_json::json!({ "plunge_feed": 20.0 })).expect("typed"));
        let c = if mcp { ApplyCuttingData::new(&w, "A") } else { ApplyCuttingData::in_tool(&w, "A") };
        h.execute(&w, c.expect("the suggestion"));
        assert_eq!(cut(&w, "A"), (5889.0, 1413.0, 20.0), "MCP: {mcp}");
        let o = op(&w, "A").origins;
        assert_eq!((o.of(Number::Feed), o.of(Number::Plunge)), (Origin::Given, Origin::Typed));
    }
}

/// Third read, F2: a number that a creation names is typed, also where it is a
/// start value of the kind (300) or the tool's own number.
#[test]
fn every_creation_keeps_the_numbers_that_it_names() {
    use camcraft_app::mcp::Server;
    use serde_json::{Value, json};
    let drill = Tool { tool_material: Some(ToolMaterial::Hss), ..shipped("DR-1000", &[]) };
    let mut s = Server::new();
    let mut id = 0;
    let mut call = |name: &str, args: Value| {
        id += 1;
        let reply = s.handle(&json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } })).expect("an answer");
        assert_ne!(reply["result"]["isError"], json!(true), "{name}: {reply}");
        reply["result"]["structuredContent"].clone()
    };
    call("add_tool", json!({ "name": "D", "definition": project::tool_to_json(&drill), "holder": "none" }));
    call("add_tool", json!({ "name": "M", "catalog": "EM-1000-4FL", "holder": "none" }));
    call("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    call("set_stock_material", json!({ "material": "mild_steel" }));
    let hole = |params: Value, name: &str| json!({ "kind": "drill", "tool": "D", "name": name, "diameter": 10.0, "depth": 5.0, "pattern": { "points": [[0.0, 0.0]] }, "params": params });
    call("add_hole_pattern", hole(json!({ "plunge_feed": 300.0 }), "Named"));
    call("add_hole_pattern", hole(json!({}), "Open"));
    call("add_operation", json!({ "kind": "face", "tool": "M", "name": "Face", "params": { "feed": 1200.0, "plunge_feed": 300.0 } }));
    let size = |feeds: Value| {
        let mut v = json!({ "tool": "M", "top_z": 20.0, "final_z": 19.0, "stepdown": 0.5, "stepover": 5.0 });
        v.as_object_mut().expect("an object").extend(feeds.as_object().expect("an object").clone());
        v
    };
    let named = call("face_to_size", size(json!({ "feed": 1200.0 })))["operation"].clone();
    let open = call("face_to_size", size(json!({})))["operation"].clone();
    call("add_quick_op", json!({ "tool": "M", "operation": "Quick", "depth": 2.0, "recipe": { "shape": "rectangle", "width": 30.0, "height": 20.0 }, "params": { "feed": 1200.0 } }));
    let job = call("get_job", json!({}));
    let feeds = |name: &Value| {
        let o = job["operations"].as_array().into_iter().flatten().find(|o| o["name"] == *name).unwrap_or_else(|| panic!("{name}"));
        let p = o["params"].as_object().and_then(|k| k.values().next()).expect("the fields");
        (p["feed"].as_f64().unwrap_or(0.0), p["plunge_feed"].as_f64().unwrap_or(0.0))
    };
    assert_eq!(feeds(&json!("Named")).1, 300.0, "stated");
    assert_eq!(feeds(&json!("Open")).1, 82.0, "left open: the suggestion");
    assert_eq!(feeds(&json!("Face")), (1200.0, 300.0));
    assert_eq!(feeds(&named).0, 1200.0);
    assert_eq!(feeds(&open).0, 1413.0);
    assert_eq!(feeds(&json!("Quick")).0, 1200.0);
}

/// Third read, R1: the count before the save is what the save moves. B runs
/// the row's speed, C has a typed speed and an automatic feed, D has all typed,
/// E is on another tool.
#[test]
fn the_count_of_a_save_is_what_it_moves() {
    let t = Tool { tool_material: Some(ToolMaterial::Carbide), feed: 1700.0, ..mill(&[row(STEEL, 9000.0, 800.0)]) };
    let (w, mut h) = doc(&[("T", t.clone()), ("U", t)], STEEL);
    for (name, on) in [("A", "T"), ("B", "T"), ("C", "T"), ("D", "T"), ("E", "U")] {
        add(&w, &mut h, "Face", name, on);
    }
    h.execute(&w, EditOperationParams::with_spindle_rpm(&w, "C", Some(4500.0)).expect("speed"));
    h.execute(&w, EditOperationParams::with_params_patch(&w, "D", &serde_json::json!({ "feed": 500.0, "plunge_feed": 100.0, "spindle_rpm": 4000.0 })).expect("all typed"));
    let before: Vec<_> = ["B", "C", "D", "E"].map(|n| cut(&w, n)).to_vec();
    let save = ApplyCuttingData::in_tool(&w, "A").expect("save");
    let said = save.others_moved(&w, "A");
    h.execute(&w, save);
    let after: Vec<_> = ["B", "C", "D", "E"].map(|n| cut(&w, n)).to_vec();
    let moved = before.iter().zip(&after).filter(|(a, b)| a != b).count();
    assert_eq!((said, moved), (2, 2), "{before:?} -> {after:?}");
}

/// Third read, R2: an operation of an old file and a copy of it, taken before
/// the first edit, end the same; a feed that only a scaled row would give is no
/// proof that the tool gave it.
#[test]
fn an_old_operation_and_its_copy_have_one_history() {
    for (feed, brass, want) in [(1800.0, 240.0, 120.0), (1200.0, 3600.0, 1200.0)] {
        let (w, mut h) = doc(&[("T", mill(&[row(STEEL, 9000.0, 1800.0), row(BRASS, 12000.0, brass)]))], STEEL);
        add(&w, &mut h, "Face", "A", "T");
        let mut file: serde_json::Value = serde_json::from_str(&project::save_text(&w).expect("save")).expect("json");
        for e in file["entities"].as_array_mut().expect("entities") {
            if let Some(o) = e.get_mut("operation").and_then(|o| o.as_object_mut()) {
                o.remove("origins");
                o.insert("spindle_rpm".into(), 6000.0.into());
                let fields = o["params"].as_object_mut().and_then(|k| k.values_mut().next()).expect("fields");
                (fields["feed"], fields["plunge_feed"]) = (feed.into(), 450.0.into());
            }
        }
        file["version"] = 101.into();
        let old = new_world();
        project::open(&old, &file.to_string()).expect("open");
        let copy = camcraft_app::cutting_law::remembered(&old, &op(&old, "A"));
        let mut h = History::default();
        let c = SetStockMaterial::new(&old, BRASS).expect("brass");
        assert_eq!(c.kept().iter().any(|(_, k)| k.contains("F1200 kept")), feed == 1200.0, "{:?}", c.kept());
        h.execute(&old, c);
        h.execute(&old, PasteOperation::new(&old, "B", copy, Vec::new()).expect("paste"));
        assert_eq!((cut(&old, "A"), cut(&old, "A").1), (cut(&old, "B"), want), "F{feed}");
    }
}

#[path = "one_law/chains.rs"]
mod chains;
#[path = "one_law/old_drills.rs"]
mod old_drills;
