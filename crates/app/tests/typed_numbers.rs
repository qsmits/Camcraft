//! A number that the user typed stays; one that nobody typed follows the
//! tool and the material; a speed and its feed come from one row of the tool.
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
    assert_eq!(kept, [("Op".to_owned(), "F1200 kept, the file does not say if it was typed (the tool: F2400)".to_owned())]);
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

/// Coordinator, 23 Dec: a speed and its feed belong together. The speed is
/// typed, the feed is not: another material gives the new row's feed per
/// tooth at the typed speed, both ways, with a line, in one undo step.
#[test]
fn a_typed_speed_takes_the_feed_per_tooth_of_the_new_material() {
    let alu = Some(WorkMaterial::Aluminium6061);
    for document in [false, true] {
        let set = |w: &World, h: &mut History, m| -> Vec<(String, String)> {
            if document {
                let c = SetWorkMaterial::new(w, m).expect("material");
                let kept = c.kept().to_vec();
                h.execute(w, c);
                kept
            } else {
                let c = SetStockMaterial::new(w, m).expect("material");
                let kept = c.kept().to_vec();
                h.execute(w, c);
                kept
            }
        };
        let t = Tool { flutes: Some(4), ..mill(&[row(STEEL, 1500.0, 120.0), row(alu, 12000.0, 2400.0)]) };
        let (w, mut h) = doc(&[("T", t)], None);
        set(&w, &mut h, STEEL);
        add(&w, &mut h, "Op", "T");
        h.execute(&w, EditOperationParams::with_spindle_rpm(&w, "Op", Some(1500.0)).expect("typed speed"));
        let steel = numbers(&op(&w, "Op"));
        assert_eq!((steel.0, steel.1), (120.0, 30.0));
        // F2400 at S12000 is 0.05 per tooth: F300 at S1500, plunge 600 -> 75.
        let kept = set(&w, &mut h, alu);
        let now = numbers(&op(&w, "Op"));
        assert_eq!((op(&w, "Op").spindle_rpm, now.0, now.1), (Some(1500.0), 300.0, 75.0), "document: {document}");
        assert_eq!(kept, [("Op".to_owned(), "S1500 kept: 0.050 mm/tooth of Aluminium 6061, F300".to_owned())]);
        h.undo(&w);
        assert_eq!((op(&w, "Op").spindle_rpm, numbers(&op(&w, "Op"))), (Some(1500.0), steel), "one undo step");
        h.redo(&w);
        let kept = set(&w, &mut h, STEEL);
        assert_eq!(numbers(&op(&w, "Op")), steel, "and back");
        assert_eq!(kept, [("Op".to_owned(), "S1500 kept: 0.020 mm/tooth of Mild steel, F120".to_owned())]);
        // Inches: the same numbers, told in inches.
        camcraft_app::units::set(&w, camcraft_app::units::Unit::Inches);
        let kept = set(&w, &mut h, alu);
        assert_eq!(numbers(&op(&w, "Op")).0, 300.0);
        assert_eq!(kept[0].1, "S1500 kept: 0.00197 in/tooth of Aluminium 6061, F11.81");
    }
}

/// The same for a drill: the feed per revolution, in the feed that posts.
#[test]
fn a_typed_drill_speed_takes_the_feed_per_revolution_of_the_new_material() {
    let alu = Some(WorkMaterial::Aluminium6061);
    let base = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("drill");
    let t = Tool { cutting: vec![row(STEEL, 1500.0, 150.0), row(alu, 6000.0, 1200.0)], ..base };
    let (w, mut h) = doc(&[("D", t.clone())], STEEL);
    let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "Drill").expect("kind"));
    seed_for_tool(&w, &mut p, &t);
    h.execute(&w, CreateOperation::new(&w, "Op", "D", SrcRef::Stock, p).expect("op"));
    h.execute(&w, EditOperationParams::with_spindle_rpm(&w, "Op", Some(2000.0)).expect("typed speed"));
    let feeds = |w: &World| match op(w, "Op").params {
        OpParams::Drill { feed, plunge_feed, .. } => (feed, plunge_feed),
        _ => panic!("a drill"),
    };
    let cmd = SetStockMaterial::new(&w, alu).expect("aluminium");
    assert_eq!(cmd.kept()[0].1, "S2000 kept: 0.200 mm/rev of Aluminium 6061, F400");
    h.execute(&w, cmd);
    assert_eq!(feeds(&w), (400.0, 400.0));
    h.execute(&w, SetStockMaterial::new(&w, STEEL).expect("steel"));
    assert_eq!(feeds(&w), (200.0, 200.0), "0.1 per revolution of the steel row at the typed S2000");
}

/// The mirror case: the feed is typed, the speed is not. The feed stays, the
/// speed is the new row's, and a chip over the table is said.
#[test]
fn a_typed_feed_stays_at_the_speed_of_the_new_material_and_an_over_load_is_said() {
    let alu = Some(WorkMaterial::Aluminium6061);
    let t = Tool { flutes: Some(4), tool_material: Some(ToolMaterial::Carbide), ..mill(&[row(STEEL, 1500.0, 120.0), row(alu, 12000.0, 2400.0)]) };
    let (w, mut h) = doc(&[("T", t)], alu);
    add(&w, &mut h, "Op", "T");
    typed(&w, &mut h, |f, _, _| *f = 2000.0);
    let cmd = SetStockMaterial::new(&w, STEEL).expect("steel");
    let kept = cmd.kept().to_vec();
    h.execute(&w, cmd);
    let o = op(&w, "Op");
    let rpm = camcraft_app::posting::posted_rpm_in(&w, &o, &tool(&w, "T"));
    assert_eq!((numbers(&o).0, o.spindle_rpm, rpm), (2000.0, None, 1500.0));
    assert!(camcraft_app::chip_pair::problem(&w, "Op", &o, &tool(&w, "T"), rpm).is_some(), "the check of the post says it too");
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept[0].1.starts_with("F2000 kept at S1500: chip load x") && kept[0].1.ends_with(" of the Mild steel table"), "{kept:?}");
    // To aluminium it is inside the table: nothing to say.
    assert!(SetStockMaterial::new(&w, alu).expect("aluminium").kept().is_empty());
}

/// A file that a person or another program changed: a name under both words
/// is typed, so it stays, and a word or a name that nobody knows is not read.
#[test]
fn a_name_under_both_words_of_the_file_is_typed() {
    use camcraft_app::operation::origins::{Number, NumberOrigins, Origin};
    let text = r#"{"tool": ["feed", "plunge_feed"], "typed": ["feed", "colour"], "guess": ["stepdown"]}"#;
    let o: NumberOrigins = serde_json::from_str(text).expect("reads");
    assert_eq!((o.of(Number::Feed), o.of(Number::Plunge), o.of(Number::Stepdown)), (Origin::Typed, Origin::Given, Origin::Unknown));
}
