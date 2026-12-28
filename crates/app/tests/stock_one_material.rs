//! The stock is the one place that states the material: a setup that takes over the stock of an
//! earlier setup reads the material of that stock, and its own word stays as it is.
//!
//! Gate map: covers app::stock_material, app::commands (SetStockMaterial, SetWorkMaterial,
//! follow), app::operation::recipe.
//! Provenance: our own tests.

use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, EditOperationParams, History, SetSetupStockSource, SetStock, SetStockMaterial, SetWorkMaterial};
use camcraft_app::operation::{KindInfo, SrcRef, recipe, seed_for_tool, seed_params};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{cutting, model, posting, project, stock_material};
use flecs_ecs::prelude::World;

const STEEL: Option<WorkMaterial> = Some(WorkMaterial::MildSteel);
const BRASS: Option<WorkMaterial> = Some(WorkMaterial::Brass);

/// Two setups with a block, a pocket in each, with a tool that has a row for steel. `carry`:
/// Setup2 takes over what Setup1 leaves.
fn doc(carry: bool) -> (World, History) {
    let (w, mut h) = (new_world(), History::default());
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    let t = Tool { feed: 3000.0, cutting: vec![CuttingRow::plain(STEEL, 1500.0, 120.0)], ..base };
    h.execute(&w, AddTool::new(&w, "T", t.clone()).expect("tool"));
    for (setup, from) in [("Setup1", None), ("Setup2", Some("Setup1"))] {
        h.execute(&w, CreateSetup::new(&w, None, from).expect("setup"));
        h.execute(&w, ActivateSetup::new(&w, Some(setup)).expect("active"));
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        if carry && from.is_some() {
            h.execute(&w, SetSetupStockSource::new(&w, setup, StockSource::FromPrevious).expect("carry"));
        }
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "2D Pocket").expect("kind"));
        seed_for_tool(&w, &mut p, &t);
        h.execute(&w, CreateOperation::new(&w, &format!("In{setup}"), "T", SrcRef::Stock, p).expect("operation"));
    }
    (w, h)
}

fn on(w: &World, h: &mut History, setup: &str) {
    h.execute(w, ActivateSetup::new(w, Some(setup)).expect("active"));
}

fn runs(w: &World, name: &str) -> (f64, f64) {
    let op = model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).expect("operation");
    let t = model::find_by_name(w, "T").and_then(|e| model::tool_of(w, &e)).expect("tool");
    (posting::posted_rpm_in(w, &op, &t), cutting::feed_of(&op.params).expect("feed"))
}

fn materials(w: &World) -> [Option<WorkMaterial>; 2] {
    ["Setup1", "Setup2"].map(|s| stock_material::of_setup(w, Some(s)))
}

#[test]
fn a_setup_that_takes_over_a_stock_has_its_material() {
    for active in ["Setup1", "Setup2"] {
        let (w, mut h) = doc(true);
        on(&w, &mut h, active);
        let cmd = SetStockMaterial::new(&w, STEEL).expect("steel");
        assert_eq!((cmd.stock_name(), cmd.seeded()), (camcraft_app::setup::stock_entity_name(&w, Some("Setup1")).as_str(), 2), "stated from {active}");
        h.execute(&w, cmd);
        assert_eq!(materials(&w), [STEEL, STEEL]);
        assert_eq!([runs(&w, "InSetup1"), runs(&w, "InSetup2")], [(1500.0, 120.0); 2]);
        assert_eq!(h.followed(), ["InSetup1 S5800 F3000 to S1500 F120", "InSetup2 S5800 F3000 to S1500 F120"]);
        assert!(SetStockMaterial::new(&w, STEEL).is_err(), "it states it already");
        h.undo(&w);
        assert_eq!((materials(&w), runs(&w, "InSetup2")), ([None, None], (5800.0, 3000.0)));
    }
}

/// Two blocks: each has its own. The second one takes over the first later, and undo gives
/// it its own again.
#[test]
fn a_setup_with_its_own_block_has_its_own_material() {
    let (w, mut h) = doc(false);
    for (setup, m) in [("Setup1", STEEL), ("Setup2", BRASS)] {
        on(&w, &mut h, setup);
        h.execute(&w, SetStockMaterial::new(&w, m).expect("material"));
    }
    assert_eq!((materials(&w), stock_material::source_setup(&w, Some("Setup2")).as_deref()), ([STEEL, BRASS], Some("Setup2")));
    assert_eq!(runs(&w, "InSetup2"), (5800.0, 3000.0));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
    assert_eq!((materials(&w), runs(&w, "InSetup2")), ([STEEL, STEEL], (1500.0, 120.0)));
    h.undo(&w);
    assert_eq!((materials(&w), runs(&w, "InSetup2")), ([STEEL, BRASS], (5800.0, 3000.0)));
}

/// A project of before has the material on the document: it opens with the same numbers, and
/// the first pick writes it on the stock.
#[test]
fn a_material_of_the_document_reads_as_that_of_the_stock() {
    let (w, mut h) = doc(true);
    h.execute(&w, SetWorkMaterial::new(&w, STEEL).expect("the document"));
    let text = project::save_text(&w).expect("save");
    let (w, mut h) = (new_world(), History::default());
    project::open(&w, &text).expect("open");
    assert_eq!((materials(&w), runs(&w, "InSetup1")), ([None, None], (1500.0, 120.0)));
    assert_eq!(stock_material::in_force(&w, Some("Setup2")), STEEL);
    assert_eq!(project::save_text(&w).expect("save"), text, "opening writes nothing");
    h.execute(&w, SetStockMaterial::new(&w, BRASS).expect("a pick"));
    assert_eq!((materials(&w), cutting::material_of(&w)), ([BRASS, BRASS], STEEL));
    assert_eq!(runs(&w, "InSetup1"), (5800.0, 3000.0));
}

/// The words: which values run, and the warning where the tool has none.
#[test]
fn the_page_says_which_values_run() {
    let (w, mut h) = doc(true);
    let said = |w: &World| {
        let op = model::find_by_name(w, "InSetup2").and_then(|e| model::operation_of(w, &e)).expect("operation");
        let t = model::find_by_name(w, "T").and_then(|e| model::tool_of(w, &e)).expect("tool");
        (recipe::line(w, &op, &t).unwrap_or_default(), recipe::missing(w, &op, &t).map(|m| m.text()))
    };
    assert_eq!(said(&w), ("The stock has no material · general values of the tool".to_owned(), None));
    h.execute(&w, SetStockMaterial::new(&w, STEEL).expect("steel"));
    assert_eq!(said(&w), ("Mild steel · values from the tool".to_owned(), None));
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::Stainless304)).expect("stainless"));
    let (line, why) = said(&w);
    assert_eq!(line, "Stainless 304 · general values of the tool");
    assert_eq!(why.as_deref(), Some("T has no values for stainless 304. It runs its general values: S5800 F3000. Suggested: S2865 F516."), "the user's own tool keeps its numbers");
    // A number that the user typed is never said to come from the tool.
    for (patch, want) in [(serde_json::json!({ "feed": 600.0 }), "Mild steel · feed typed by you"), (serde_json::json!({ "spindle_rpm": 2400.0 }), "Mild steel · speed typed by you"), (serde_json::json!({ "spindle_rpm": 2400.0, "feed": 600.0 }), "Mild steel · speed and feed typed by you")] {
        let (w, mut h) = doc(true);
        h.execute(&w, SetStockMaterial::new(&w, STEEL).expect("steel"));
        h.execute(&w, EditOperationParams::with_params_patch(&w, "InSetup2", &patch).expect("typed"));
        assert_eq!(said(&w).0, want);
    }
}

/// The message after a change of the material: only what happened.
#[test]
fn the_message_says_what_a_material_changed() {
    let mut said = Vec::new();
    for patch in [None, Some(serde_json::json!({ "feed": 2900.0 })), Some(serde_json::json!({ "spindle_rpm": 1000.0, "feed": 60.0 }))] {
        let (w, mut h) = doc(true);
        if let Some(patch) = patch {
            h.execute(&w, EditOperationParams::with_params_patch(&w, "InSetup1", &patch).expect("typed"));
        }
        let cmd = SetStockMaterial::new(&w, STEEL).expect("steel");
        let words = cmd.clone();
        h.execute(&w, cmd);
        said.push(words.message(h.moves()));
    }
    assert_eq!(said, [
        "Stock is now mild steel. 2 operations have new speeds and feeds.",
        "Stock is now mild steel. 1 operation has a new speed and feed. InSetup1: your feed went from F2900 to F750 for mild steel.",
        "Stock is now mild steel. 1 operation has a new speed and feed. InSetup1 keeps your S1000 F60. Check them for mild steel.",
    ]);
}

/// The operation of the last setup on S1500 F120 of steel or on the general S5800 F3000.
fn carried(w: &World) -> (f64, f64) {
    runs(w, "InSetup2")
}

/// The S and the F words of the program of `setup`, each one time.
fn words(w: &World, h: &mut History, setup: &str) -> Vec<String> {
    on(w, h, setup);
    let of = |name: &str| model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).and_then(|op| op.setup);
    let heights = serde_json::json!({ "top_z": { "reference": "top_of_stock", "offset": 0.0 }, "bottom_z": { "reference": "top_of_stock", "offset": -2.0 } });
    for (name, _) in model::named_entities(w).into_iter().filter(|(_, e)| model::is_operation(w, e)) {
        if of(&name).as_deref() != Some(setup) {
            h.execute(w, camcraft_app::commands::DeleteOperation::new(w, &name).expect("delete"));
            continue;
        }
        h.execute(w, EditOperationParams::with_params_patch(w, &name, &heights).expect("heights"));
        h.execute(w, camcraft_app::commands::GenerateOperation::new(w, &name).expect("generate"));
    }
    let text = posting::post_setup_unwritten(w).expect("the post").program;
    let mut out: Vec<String> = Vec::new();
    for word in text.split_whitespace().filter(|w| w.starts_with(['S', 'F']) && w[1..].starts_with(|c: char| c.is_ascii_digit())) {
        if !out.iter().any(|w| w == word) {
            out.push(word.to_owned());
        }
    }
    out.sort();
    out
}

/// #9632: three setups on one block of brass. The first stock is deleted and made again, and
/// steel is picked on it: the program of each setup is that of steel.
#[test]
fn a_block_that_is_made_again_gives_its_material_to_each_setup_on_it() {
    let (w, mut h) = doc(true);
    h.execute(&w, SetWorkMaterial::new(&w, STEEL).expect("the document"));
    on(&w, &mut h, "Setup1");
    h.execute(&w, SetStockMaterial::new(&w, BRASS).expect("brass"));
    h.execute(&w, CreateSetup::new(&w, None, Some("Setup2")).expect("setup"));
    on(&w, &mut h, "Setup3");
    h.execute(&w, SetSetupStockSource::new(&w, "Setup3", StockSource::FromPrevious).expect("carry"));
    let t = model::find_by_name(&w, "T").and_then(|e| model::tool_of(&w, &e)).expect("tool");
    let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "2D Pocket").expect("kind"));
    seed_for_tool(&w, &mut p, &t);
    h.execute(&w, CreateOperation::new(&w, "InSetup3", "T", SrcRef::Stock, p).expect("operation"));
    let all = |w: &World| ["InSetup1", "InSetup2", "InSetup3"].map(|name| runs(w, name));
    assert_eq!(all(&w), [(5800.0, 3000.0); 3]);
    on(&w, &mut h, "Setup1");
    let first = camcraft_app::setup::stock_entity_name(&w, Some("Setup1"));
    h.execute(&w, camcraft_app::commands::DeleteEntity::new(&w, &first).expect("delete"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let _ = SetStockMaterial::new(&w, STEEL).map(|cmd| h.execute(&w, cmd));
    assert_eq!(all(&w), [(1500.0, 120.0); 3]);
    for setup in ["Setup1", "Setup2", "Setup3"] {
        let copy = new_world();
        project::open(&copy, &project::save_text(&w).expect("save")).expect("open");
        assert_eq!(words(&copy, &mut History::default(), setup), ["F120.", "F30.", "S1500"], "{setup}");
    }
}

/// Setup2 has steel on its own block. It takes over the brass of Setup1 and goes back: its own
/// word was never touched.
#[test]
fn its_own_material_is_there_when_a_setup_goes_back_to_its_stock() {
    let (w, mut h) = doc(false);
    for (setup, m) in [("Setup1", BRASS), ("Setup2", STEEL)] {
        on(&w, &mut h, setup);
        h.execute(&w, SetStockMaterial::new(&w, m).expect("material"));
    }
    for _ in 0..2 {
        assert_eq!((materials(&w), carried(&w)), ([BRASS, STEEL], (1500.0, 120.0)));
        h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
        assert_eq!((materials(&w), carried(&w)), ([BRASS, BRASS], (5800.0, 3000.0)));
        // The file says it, and an older build does not open it with the other reading.
        let text = project::save_text(&w).expect("save");
        let version = |text: &str| serde_json::from_str::<serde_json::Value>(text).expect("json")["version"].clone();
        assert!(version(&text) == project::BLOCK_MATERIAL_PROJECT_VERSION && text.contains("block_material"), "{}", version(&text));
        // One material for both: the file keeps the version that it had.
        let (one, mut steps) = (new_world(), History::default());
        project::open(&one, &text).expect("open");
        on(&one, &mut steps, "Setup1");
        steps.execute(&one, SetStockMaterial::new(&one, STEEL).expect("steel"));
        let one = project::save_text(&one).expect("save");
        assert!(version(&one).as_u64() < Some(u64::from(project::BLOCK_MATERIAL_PROJECT_VERSION)) && !one.contains("block_material"), "{}", version(&one));
        let again = new_world();
        project::open(&again, &text).expect("open");
        assert_eq!((materials(&again), carried(&again)), ([BRASS, BRASS], (5800.0, 3000.0)));
        h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::Own).expect("its own"));
    }
    assert!(!project::save_text(&w).expect("save").contains("block_material"));
}

/// Setup2 has no block of its own: the material is that of the stock that it takes over, also
/// for the check of the chip load, and also in the file.
#[test]
fn a_setup_without_a_block_reads_the_stock_that_it_takes_over() {
    let (w, mut h) = doc(true);
    on(&w, &mut h, "Setup1");
    h.execute(&w, SetStockMaterial::new(&w, STEEL).expect("steel"));
    h.execute(&w, camcraft_app::commands::DeleteEntity::new(&w, "Setup2/Stock").expect("delete the block"));
    assert!(camcraft_app::setup::stock_entity(&w, Some("Setup2")).is_none());
    assert_eq!((stock_material::in_force(&w, Some("Setup2")), carried(&w)), (STEEL, (1500.0, 120.0)));
    let again = new_world();
    project::open(&again, &project::save_text(&w).expect("save")).expect("open");
    assert_eq!((stock_material::in_force(&again, Some("Setup2")), carried(&again)), (STEEL, (1500.0, 120.0)));
    h.execute(&w, EditOperationParams::with_params_patch(&w, "InSetup2", &serde_json::json!({ "spindle_rpm": 1500.0, "feed": 3000.0 })).expect("typed"));
    let op = model::find_by_name(&w, "InSetup2").and_then(|e| model::operation_of(&w, &e)).expect("operation");
    let t = model::find_by_name(&w, "T").and_then(|e| model::tool_of(&w, &e)).expect("tool");
    assert!(camcraft_app::chip_pair::problem(&w, "InSetup2", &op, &t, 1500.0).is_some_and(|p| p.contains("mm/tooth")), "the check has the steel");
}

/// A project of before in which the setup that takes over runs another material opens with it
/// and says so; the next pick gives both one.
#[test]
fn a_project_of_before_keeps_two_materials_until_the_next_pick() {
    for own in [STEEL, None] {
        let (w, mut h) = doc(false);
        for (setup, m) in [("Setup1", if own.is_none() { STEEL } else { BRASS }), ("Setup2", own)] {
            on(&w, &mut h, setup);
            if m.is_some() {
                h.execute(&w, SetStockMaterial::new(&w, m).expect("material"));
            }
        }
        let first = materials(&w)[0];
        // What an older build wrote: the setup takes over, and its block has its own word.
        let mut file: serde_json::Value = serde_json::from_str(&project::save_text(&w).expect("save")).expect("json");
        let setup = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Setup2").expect("Setup2");
        setup["setup"]["stock_source"] = serde_json::json!("from_previous");
        let before = carried(&w);
        let (w, mut h) = (new_world(), History::default());
        project::open(&w, &file.to_string()).expect("open");
        assert_eq!((materials(&w), carried(&w)), ([first, own], before), "it runs what it ran");
        assert!(stock_material::keeps_its_own(&w, Some("Setup2")));
        // The program is the one of the material that `main` reads there.
        let (copy, mut steps) = (new_world(), History::default());
        project::open(&copy, &file.to_string()).expect("open");
        let want = if own.is_some() { ["F120.", "F30.", "S1500"] } else { ["F3000.", "F750.", "S5800"] };
        assert_eq!(words(&copy, &mut steps, "Setup2"), want);
        let text = project::save_text(&w).expect("save");
        let version = |text: &str| serde_json::from_str::<serde_json::Value>(text).expect("json")["version"].clone();
        // The next save says it, so an older build does not take the word away.
        assert!(text.contains("\"block_material\": false") && version(&text) == project::BLOCK_MATERIAL_PROJECT_VERSION);
        let again = new_world();
        project::open(&again, &text).expect("open");
        assert_eq!((materials(&again), carried(&again)), ([first, own], before));
        on(&w, &mut h, "Setup1");
        h.execute(&w, SetStockMaterial::new(&w, first).expect("the same material is a pick too"));
        assert_eq!(materials(&w), [first, first]);
        h.undo(&w);
        assert_eq!((materials(&w), carried(&w)), ([first, own], before));
    }
}

/// A copy of the datum that no operation uses stands between. The simulation goes past it, so
/// its old word is not read.
#[test]
fn an_unused_copy_of_the_datum_does_not_give_its_old_material() {
    let (w, mut h) = (new_world(), History::default());
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    let t = Tool { feed: 3000.0, cutting: vec![CuttingRow::plain(STEEL, 1500.0, 120.0)], ..base };
    h.execute(&w, AddTool::new(&w, "T", t.clone()).expect("tool"));
    h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    h.execute(&w, SetStockMaterial::new(&w, BRASS).expect("brass"));
    h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
    on(&w, &mut h, "Setup1");
    h.execute(&w, SetStockMaterial::new(&w, STEEL).expect("steel"));
    h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup3"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup3", StockSource::FromPrevious).expect("carry"));
    for setup in ["Setup1", "Setup3"] {
        on(&w, &mut h, setup);
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "2D Pocket").expect("kind"));
        seed_for_tool(&w, &mut p, &t);
        h.execute(&w, CreateOperation::new(&w, &format!("In{setup}"), "T", SrcRef::Stock, p).expect("operation"));
    }
    assert_eq!((materials(&w)[1], stock_material::of_setup(&w, Some("Setup3"))), (BRASS, STEEL));
    assert_eq!(runs(&w, "InSetup3"), (1500.0, 120.0));
}
