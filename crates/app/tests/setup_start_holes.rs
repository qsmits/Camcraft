//! Flow slice 51b (#3183): a setup keeps its start holes. The holes ride
//! the setup row of the project file as the additive `start_holes` key
//! (absent = none, no version step), `SetStartHoles` states them as one
//! undo step, a hole that is not finite is refused by its number, and MCP
//! sets and reads them. The tie `made_by` has its own suite
//! (`start_hole_tie.rs`).
//! Provenance: our own fixtures over our own commands; no vendor material.
//!
//! Gate map (flow 51b): covers app::setup_start_holes, app::commands
//! (SetStartHoles, DeleteSetup undo), app::project (SetupWireDto),
//! app::mcp::start_holes_tools.
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use camcraft_app::commands::setup_start_holes::SetStartHoles;
use camcraft_app::commands::{CreateSetup, DeleteSetup, History, SetStock};
use camcraft_app::mcp::Server;
use camcraft_app::project;
use camcraft_app::setup_start_holes::{self as store, HoleTie, StartHole};
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

fn doc() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 80.0, dz: 20.0 }, Default::default());
    h.execute(&world, stock.expect("box stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    (world, h)
}

fn hole(x: f64, y: f64) -> StartHole {
    StartHole { at: [x, y], made_by: None, legacy: false }
}

fn two_holes() -> Vec<StartHole> {
    vec![
        hole(10.0, 5.5),
        StartHole { at: [60.25, -4.0], made_by: Some(HoleTie { op: "Drill1".into(), at: [60.25, -4.0] }), legacy: false },
    ]
}

fn pair() -> Vec<StartHole> {
    vec![hole(10.0, 5.5), hole(60.25, -4.0)]
}

fn saved(world: &World) -> String {
    project::save_text(world).expect("save")
}

#[test]
fn start_holes_round_trip_with_and_without_made_by() {
    let (world, _h) = doc();
    // A tie whose operation is gone is kept (flow slice 50): the command makes
    // no new one, a file can hold one.
    let setup = camcraft_app::model::find_by_name(&world, "Setup1").expect("the setup");
    assert!(SetStartHoles::new(&world, "Setup1", two_holes()).expect_err("no Drill1").to_string().contains("start hole 2: the hole operation 'Drill1' is gone"));
    store::set(&world, &setup, two_holes());
    let text = saved(&world);
    assert!(text.contains("\"start_holes\""), "{text}");
    assert_eq!(text.matches("\"made_by\"").count(), 1, "only the tied hole writes made_by: {text}");
    assert!(text.contains("\"op\": \"Drill1\""), "{text}");
    let back = new_world();
    project::open(&back, &text).expect("the holes open");
    assert_eq!(store::of(&back, "Setup1"), two_holes(), "both holes, the tie included, come back");
    assert_eq!(saved(&back), text, "saves as it was");
}

#[test]
fn an_absent_key_saves_byte_identical() {
    let (world, mut h) = doc();
    let before = saved(&world);
    assert!(!before.contains("start_holes"), "no key without holes: {before}");
    h.execute(&world, SetStartHoles::new(&world, "Setup1", vec![hole(1.0, 2.0)]).expect("holes"));
    h.execute(&world, SetStartHoles::new(&world, "Setup1", Vec::new()).expect("clear"));
    assert_eq!(saved(&world), before, "cleared holes save as none");
    let back = new_world();
    project::open(&back, &before).expect("opens");
    assert_eq!(saved(&back), before, "byte for byte");
}

#[test]
fn old_project_without_start_holes_loads() {
    let text = r#"{
        "version": 21,
        "active_setup": "Setup1",
        "entities": [
            {"name": "Setup1", "translation": [0.0, 0.0, 0.0], "kind": "setup",
             "setup": {"stock": "Stock", "wcs": ["G54"]}},
            {"name": "Stock", "translation": [0.0, 0.0, 0.0], "kind": "stock",
             "stock": {"box": {"dx": 40.0, "dy": 40.0, "dz": 20.0}}}
        ]
    }"#;
    let world = new_world();
    project::open(&world, text).expect("an old file opens");
    assert!(store::of(&world, "Setup1").is_empty());
    assert!(!saved(&world).contains("start_holes"));
}

#[test]
fn set_start_holes_undoes_and_redoes() {
    let (world, mut h) = doc();
    h.execute(&world, SetStartHoles::new(&world, "Setup1", vec![hole(1.0, 1.0)]).expect("first"));
    h.execute(&world, SetStartHoles::new(&world, "Setup1", pair()).expect("second"));
    assert!(h.undo(&world));
    assert_eq!(store::of(&world, "Setup1"), vec![hole(1.0, 1.0)]);
    assert!(h.undo(&world));
    assert!(store::of(&world, "Setup1").is_empty());
    assert!(h.redo(&world) && h.redo(&world));
    assert_eq!(store::of(&world, "Setup1"), pair());
    let same = SetStartHoles::new(&world, "Setup1", pair()).expect_err("a no-op");
    assert!(same.to_string().contains("already states"), "{same}");
    // Deleting the setup and undoing that puts its holes back.
    let only = camcraft_app::commands::setup_delete::only_setup_holds(&world, "Setup1");
    assert!(only.contains(&"its start holes"), "{only:?}");
    h.execute(&world, DeleteSetup::new(&world, "Setup1").expect("delete"));
    assert!(store::of(&world, "Setup1").is_empty());
    assert!(h.undo(&world));
    assert_eq!(store::of(&world, "Setup1"), pair());
}

#[test]
fn a_non_finite_hole_is_refused_by_name() {
    let (world, _h) = doc();
    let why = SetStartHoles::new(&world, "Setup1", vec![hole(0.0, 0.0), hole(0.0, f64::NAN)]).expect_err("NaN");
    let why = why.to_string();
    assert!(why.contains("setup 'Setup1'") && why.contains("start hole 2") && why.contains("y is not a finite"), "{why}");
    let why = SetStartHoles::new(&world, "Stock", vec![hole(0.0, 0.0)]).expect_err("not a setup").to_string();
    assert!(why.contains("'Stock' is not a setup"), "{why}");
    // In a file: a number no command would accept is a corrupt file.
    let (world, mut h) = doc();
    h.execute(&world, SetStartHoles::new(&world, "Setup1", vec![hole(10.0, 5.5)]).expect("holes"));
    let mut file: Value = serde_json::from_str(&saved(&world)).expect("project JSON");
    let rows = file["entities"].as_array_mut().expect("entities");
    let row = rows.iter_mut().find(|e| e["name"] == json!("Setup1")).expect("the setup row");
    row["setup"]["start_holes"][0]["at"][0] = json!(1.0e9);
    let refused = project::open(&new_world(), &file.to_string()).expect_err("past any machine").to_string();
    assert!(refused.contains("setup 'Setup1'") && refused.contains("start hole 1"), "{refused}");
}

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
                          "params": { "name": name, "arguments": args } });
        let reply = self.server.handle(&msg).expect("a request gets a response");
        let result = &reply["result"];
        let is_err = result["isError"] == json!(true);
        (is_err, if is_err { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() })
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, body) = self.call(name, args);
        assert!(!err, "{name} refused: {body}");
        body
    }

    fn refused(&mut self, name: &str, args: Value) -> String {
        let (err, body) = self.call(name, args);
        assert!(err, "{name} should have refused, got {body}");
        body.as_str().unwrap_or_default().to_owned()
    }
}

#[test]
fn mcp_sets_and_reads_start_holes() {
    let mut c = Client { server: Server::new(), next: 2 };
    let init = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
    c.server.handle(&init).expect("initialize");
    assert!(c.refused("get_start_holes", json!({})).contains("add_setup"));
    c.ok("set_stock", json!({ "box": { "dx": 120.0, "dy": 80.0, "dz": 20.0 } }));
    c.ok("add_setup", json!({}));
    assert_eq!(c.ok("get_start_holes", json!({})), json!({ "setup": "Setup1", "holes": [], "sources": [] }));
    let set = c.ok("set_start_holes", json!({ "holes": [{ "at": [10.0, 5.5] }, { "at": [60.0, 40.0] }] }));
    // B4 (final review): each hole also says where it stands in the setup.
    let want = json!([
        { "at": [10.0, 5.5], "in_setup": [10.0, 5.5], "made_by": null, "problem": null },
        { "at": [60.0, 40.0], "in_setup": [60.0, 40.0], "made_by": null, "problem": null },
    ]);
    assert_eq!(set["holes"], want);
    assert_eq!(c.ok("get_start_holes", json!({ "setup": "Setup1" }))["holes"], want);
    let why = c.refused("set_start_holes", json!({ "holes": [{ "at": [1.0, 2.0], "made_by": { "op": "Drill1" } }] }));
    assert!(why.contains("start hole 1") && why.contains("\"at\" must be"), "{why}");
    let why = c.refused("set_start_holes", json!({ "holes": [{ "at": [1.0, 2.0], "made_by": { "op": "Drill1", "at": [1.0, 2.0] } }] }));
    assert!(why.contains("the hole operation 'Drill1' is gone"), "{why}");
    let why = c.refused("set_start_holes", json!({ "holes": [{ "at": [1.0] }] }));
    assert!(why.contains("\"at\" must be [x, y]"), "{why}");
    let why = c.refused("set_start_holes", json!({ "holes": [{ "at": [1.0, 2.0e6] }] }));
    assert!(why.contains("start hole 1") && why.contains("past any machine"), "{why}");
    c.ok("undo", json!({}));
    assert_eq!(c.ok("get_start_holes", json!({}))["holes"], json!([]), "undo takes the holes back");
    c.ok("redo", json!({}));
    assert_eq!(c.ok("get_start_holes", json!({}))["holes"], want, "redo makes them again");
    c.ok("set_start_holes", json!({ "holes": [] }));
    assert_eq!(c.ok("get_start_holes", json!({}))["holes"], json!([]), "an empty list clears them");
}

/// Flow slice 51c: `set_setup_wire` runs `RetoolSetupWire`; its refusals
/// come back by name (a wire the document lacks, a setup with no Wire
/// Contour).
#[test]
fn mcp_set_setup_wire_refuses_by_name() {
    let mut c = Client { server: Server::new(), next: 2 };
    let init = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
    c.server.handle(&init).expect("initialize");
    c.ok("set_stock", json!({ "box": { "dx": 120.0, "dy": 80.0, "dz": 20.0 } }));
    c.ok("add_setup", json!({}));
    let why = c.refused("set_setup_wire", json!({ "wire": "EDM-W099" }));
    assert!(why.contains("no tool named 'EDM-W099'"), "{why}");
    let why = c.refused("set_setup_wire", json!({ "wire": "EDM-W025", "setup": "Nope" }));
    assert!(why.contains("no setup named 'Nope'"), "{why}");
    let why = c.refused("set_setup_wire", json!({}));
    assert!(why.contains("\"wire\" is required"), "{why}");
}
