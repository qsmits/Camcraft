//! A number that the user typed stays; one that nobody typed follows the
//! tool and the material; a speed and its feed come from one row of the tool
//! (the last review of 23 Dec: B7, B8, B13, B14).
//!
//! Gate map: covers app::operation::origins, app::cutting_rows (follow),
//! app::commands (SetStockMaterial, SetWorkMaterial, EditOperationLinks,
//! EditOperationParams, ApplyCuttingData), app::project (the numbers' origin).
//! Provenance: our own tests over our own commands.

use camcraft_app::commands::{AddTool, ApplyCuttingData, CreateOperation, EditOperationLinks, EditOperationParams, History, SetStock, SetStockMaterial, SetWorkMaterial};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{cutting_rows, model};
use flecs_ecs::prelude::World;

const STEEL: Option<WorkMaterial> = Some(WorkMaterial::MildSteel);
const BRASS: Option<WorkMaterial> = Some(WorkMaterial::Brass);

fn mill(rows: &[CuttingRow]) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog tool");
    Tool { cutting: rows.to_vec(), ..base }
}

fn row(material: Option<WorkMaterial>, rpm: f64, feed: f64) -> CuttingRow {
    CuttingRow::plain(material, rpm, feed)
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

fn add(w: &World, h: &mut History, name: &str, tool_name: &str) {
    let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "2D Pocket").expect("kind"));
    seed_for_tool(w, &mut p, &tool(w, tool_name));
    h.execute(w, CreateOperation::new(w, name, tool_name, SrcRef::Stock, p).expect("op"));
}

/// (feed, plunge feed, stepdown) of a Pocket.
fn numbers(o: &Operation) -> (f64, f64, f64) {
    let OpParams::Pocket { feed, plunge_feed, stepdown, .. } = &o.params else { panic!("a pocket") };
    (*feed, *plunge_feed, *stepdown)
}

fn typed(w: &World, h: &mut History, edit: impl FnOnce(&mut f64, &mut f64, &mut f64)) {
    let mut p = op(w, "Op").params;
    if let OpParams::Pocket { feed, plunge_feed, stepdown, .. } = &mut p {
        edit(feed, plunge_feed, stepdown);
    }
    h.execute(w, EditOperationParams::new(w, "Op", p).expect("typed"));
}

/// B7: 1200 is also the number that a new operation without a tool starts with.
#[test]
fn a_typed_feed_stays_when_the_material_changes() {
    let t = mill(&[row(STEEL, 9000.0, 1800.0), row(BRASS, 12000.0, 2400.0)]);
    for document in [false, true] {
        let (w, mut h) = doc(&[("T", t.clone())], if document { None } else { STEEL });
        if document {
            h.execute(&w, SetWorkMaterial::new(&w, STEEL).expect("steel"));
        }
        add(&w, &mut h, "Op", "T");
        assert_eq!(numbers(&op(&w, "Op")).0, 1800.0);
        typed(&w, &mut h, |f, _, _| *f = 1200.0);
        if document {
            h.execute(&w, SetWorkMaterial::new(&w, BRASS).expect("brass"));
        } else {
            h.execute(&w, SetStockMaterial::new(&w, BRASS).expect("brass"));
        }
        let (feed, plunge, _) = numbers(&op(&w, "Op"));
        assert_eq!(feed, 1200.0, "the typed feed stays (document: {document})");
        assert_eq!(plunge, 600.0, "the plunge feed that nobody typed follows (document: {document})");
    }
}

/// B8: a typed depth stays on another tool, and one that nobody typed follows.
#[test]
fn a_typed_stepdown_stays_when_the_tool_changes() {
    let of = |down: f64| mill(&[CuttingRow { stepdown: Some(down), ..row(STEEL, 1500.0, 120.0) }]);
    for (depth, want) in [(Some(0.37), 0.37), (None, 3.0)] {
        let (w, mut h) = doc(&[("T", of(1.0)), ("U", of(3.0))], STEEL);
        add(&w, &mut h, "Op", "T");
        if let Some(depth) = depth {
            typed(&w, &mut h, |_, _, d| *d = depth);
        }
        h.execute(&w, EditOperationLinks::new(&w, "Op", Some("U"), None).expect("tool change"));
        assert_eq!(numbers(&op(&w, "Op")).2, want);
    }
}

/// B13: the suggestion for steel does not become the speed of another
/// material's operation on the same tool.
#[test]
fn a_suggestion_in_the_tool_leaves_its_general_values() {
    let t = Tool { tool_material: Some(ToolMaterial::Carbide), flutes: Some(4), ..mill(&[]) };
    let (w, mut h) = doc(&[("T", t.clone())], STEEL);
    add(&w, &mut h, "Op", "T");
    let s = camcraft_app::cutting::suggest(&w, "Op").expect("a suggestion");
    assert_ne!(s.rpm, t.rpm, "else this proves nothing");
    h.execute(&w, ApplyCuttingData::new(&w, "Op").expect("apply"));
    let now = tool(&w, "T");
    let pair = |m| cutting_rows::row_in(&now, m).map(|r| (r.rpm, r.feed));
    assert_eq!(pair(STEEL), Some((s.rpm, s.feed)), "the steel operation runs the suggestion");
    assert_eq!(pair(BRASS), Some((t.rpm, t.feed)), "an operation in brass runs what it ran");
}

/// B14: a document in aluminium, a stock in steel, and a tool with general
/// values and an aluminium row: the steel operation takes the general pair.
#[test]
fn a_new_operation_takes_speed_and_feed_from_one_row() {
    let t = Tool { rpm: 3000.0, feed: 300.0, tool_material: None, ..mill(&[row(Some(WorkMaterial::ALL[0]), 6000.0, 900.0)]) };
    let (w, mut h) = doc(&[], STEEL);
    h.execute(&w, SetWorkMaterial::new(&w, Some(WorkMaterial::ALL[0])).expect("document"));
    h.execute(&w, AddTool::new(&w, "T", t).expect("tool"));
    add(&w, &mut h, "Op", "T");
    let o = op(&w, "Op");
    let speed = camcraft_app::posting::posted_rpm_in(&w, &o, &tool(&w, "T"));
    assert_eq!((speed, numbers(&o).0, numbers(&o).1), (3000.0, 300.0, 75.0));
}

/// A typed depth that the new tool cannot take gives way, with a line; the
/// page and the command say it.
#[test]
fn a_typed_stepdown_over_the_cutting_length_gives_way_with_a_line() {
    let short = Tool { flute_len: 2.0, ..mill(&[]) };
    let (w, mut h) = doc(&[("T", mill(&[])), ("U", short)], None);
    add(&w, &mut h, "Op", "T");
    typed(&w, &mut h, |_, _, d| *d = 5.0);
    let cmd = EditOperationLinks::new(&w, "Op", Some("U"), None).expect("tool change");
    assert_eq!(cmd.kept(), Some("stepdown 5.000 mm is too much for U: 2.000 mm taken"));
    h.execute(&w, cmd);
    assert_eq!(numbers(&op(&w, "Op")).2, 2.0);
}

/// The file remembers what was typed; a file of before does not, keeps the
/// number that it cannot judge, and says so.
#[test]
fn a_saved_project_remembers_and_an_old_one_asks_no_number() {
    use camcraft_app::project;
    let t = mill(&[row(STEEL, 9000.0, 1800.0), row(BRASS, 12000.0, 2400.0)]);
    let saved = |feed: Option<f64>, old: bool| {
        let (w, mut h) = doc(&[("T", t.clone())], STEEL);
        add(&w, &mut h, "Op", "T");
        if let Some(v) = feed {
            typed(&w, &mut h, |f, _, _| *f = v);
        }
        let mut text = project::save_text(&w).expect("save");
        if old {
            let mut v: serde_json::Value = serde_json::from_str(&text).expect("json");
            let mut gone = 0;
            for e in v["entities"].as_array_mut().expect("entities") {
                if let Some(o) = e.get_mut("operation").and_then(|o| o.as_object_mut()) {
                    gone += usize::from(o.remove("origins").is_some());
                }
            }
            assert_eq!(gone, 1, "the memory was in the file");
            text = v.to_string();
        }
        let back = new_world();
        project::open(&back, &text).expect("open");
        let cmd = SetStockMaterial::new(&back, BRASS).expect("brass");
        let kept = cmd.kept().to_vec();
        History::default().execute(&back, cmd);
        (numbers(&op(&back, "Op")).0, kept)
    };
    assert_eq!(saved(None, false), (2400.0, vec![]));
    assert_eq!(saved(Some(1200.0), false), (1200.0, vec![]), "typed, and remembered");
    assert_eq!(saved(Some(2400.0), false).0, 2400.0);
    // Without the memory: exactly the steel row's follows, a number of its own
    // stays, and 1200 (also a start value) stays with a line.
    assert_eq!(saved(None, true), (2400.0, vec![]));
    assert_eq!(saved(Some(1111.0), true), (1111.0, vec![]));
    let (feed, kept) = saved(Some(1200.0), true);
    assert_eq!(feed, 1200.0);
    assert_eq!(kept, ["Op: F1200 kept, the file does not say if it was typed (the tool: F2400)"]);
}

/// A patch that names a number states it, also with the value that it had.
#[test]
fn a_number_that_a_patch_names_is_typed() {
    let t = mill(&[row(STEEL, 9000.0, 1800.0), row(BRASS, 12000.0, 2400.0)]);
    let (w, mut h) = doc(&[("T", t)], STEEL);
    add(&w, &mut h, "Op", "T");
    h.execute(&w, EditOperationParams::with_params_patch(&w, "Op", &serde_json::json!({ "feed": 1800.0 })).expect("patch"));
    h.execute(&w, SetStockMaterial::new(&w, BRASS).expect("brass"));
    assert_eq!(numbers(&op(&w, "Op")).0, 1800.0);
}
