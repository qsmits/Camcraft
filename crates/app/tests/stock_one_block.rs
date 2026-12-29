//! #9632: one block has one material. A setup that takes over the stock of an earlier setup
//! reads the material there, in the program and in the check of the chip load, whichever
//! command changed it; its own stock keeps its word.
//!
//! Gate map: covers app::stock_material, app::commands (SetStockMaterial, SetSetupStockSource,
//! block_material), app::project (block_material_version), app::chip_pair.
//! Provenance: our own tests.

use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, DeleteEntity, DeleteOperation, EditOperationParams, GenerateOperation, History, SetSetupStockSource, SetStock, SetStockMaterial, SetWorkMaterial};
use camcraft_app::operation::{KindInfo, SrcRef, seed_for_tool, seed_params};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{chip_pair, model, posting, project, setup, stock_material};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

const STEEL: Option<WorkMaterial> = Some(WorkMaterial::MildSteel);
const BRASS: Option<WorkMaterial> = Some(WorkMaterial::Brass);
/// The words of the program in steel (the row of the tool), and in another material (its
/// general speed, with the start feed of a Face).
const IN_STEEL: [&str; 3] = ["S1500", "F300.", "F120."];
const GENERAL: [&str; 3] = ["S4000", "F300.", "F1200."];
/// [`GENERAL`] after a command that gives it steel: F120 of the row, and the plunge feed that
/// keeps its feed per tooth.
const LOWERED: [&str; 3] = ["S1500", "F112.", "F120."];

struct Doc {
    w: World,
    h: History,
}

impl Doc {
    /// `setups` setups with a block and a Face in each.
    fn new(setups: usize) -> Self {
        Self::with(setups, None, None)
    }

    /// The same; the `document` and each block state a material before the Face is made.
    fn with(setups: usize, document: Option<WorkMaterial>, block: Option<WorkMaterial>) -> Self {
        let mut d = Self::empty((4000.0, 800.0), &[(STEEL, 1500.0, 120.0)]);
        if document.is_some() {
            d.h.execute(&d.w, SetWorkMaterial::new(&d.w, document).expect("the document"));
        }
        for i in 1..=setups {
            d.setup(None);
            d.on(i);
            d.stock();
            if block.is_some() {
                d.material(i, block);
            }
            d.face(i);
        }
        d
    }

    /// The tool T with a speed and a feed for each material, and rows.
    fn empty((rpm, feed): (f64, f64), rows: &[(Option<WorkMaterial>, f64, f64)]) -> Self {
        let mut d = Self { w: new_world(), h: History::default() };
        d.tool("T", (rpm, feed), rows);
        d
    }

    fn tool(&mut self, name: &str, (rpm, feed): (f64, f64), rows: &[(Option<WorkMaterial>, f64, f64)]) {
        let t = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
        let cutting = rows.iter().map(|(m, s, f)| CuttingRow::plain(*m, *s, *f)).collect();
        let t = Tool { rpm, feed, tool_material: Some(ToolMaterial::Carbide), cutting, ..t };
        self.h.execute(&self.w, AddTool::new(&self.w, name, t).expect("tool"));
    }

    fn setup(&mut self, from: Option<&str>) {
        self.h.execute(&self.w, CreateSetup::new(&self.w, None, from).expect("setup"));
    }

    fn on(&mut self, setup: usize) {
        self.h.execute(&self.w, ActivateSetup::new(&self.w, Some(&name(setup))).expect("active"));
    }

    fn stock(&mut self) {
        self.h.execute(&self.w, SetStock::new(&self.w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    }

    fn face(&mut self, setup: usize) {
        let t = model::find_by_name(&self.w, "T").and_then(|e| model::tool_of(&self.w, &e)).expect("tool");
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "Face").expect("kind"));
        seed_for_tool(&self.w, &mut p, &t);
        self.h.execute(&self.w, CreateOperation::new(&self.w, &format!("Op{setup}"), "T", SrcRef::Stock, p).expect("operation"));
    }

    fn material(&mut self, setup: usize, m: Option<WorkMaterial>) {
        self.on(setup);
        self.h.execute(&self.w, SetStockMaterial::new(&self.w, m).expect("material"));
    }

    fn source(&mut self, setup: usize, source: StockSource) {
        self.h.execute(&self.w, SetSetupStockSource::new(&self.w, &name(setup), source).expect("source"));
    }

    fn delete_stock(&mut self, setup: usize) {
        let stock = setup::stock_entity_name(&self.w, Some(&name(setup)));
        self.h.execute(&self.w, DeleteEntity::new(&self.w, &stock).expect("delete"));
    }

    fn reads(&self, setup: usize) -> Option<WorkMaterial> {
        stock_material::in_force(&self.w, Some(&name(setup)))
    }

    /// The S and the F words of the program of `setup`, each one time, from a copy with
    /// the operation of that setup alone.
    fn words(&self, setup: usize) -> Vec<String> {
        let mut d = Self::open(&project::save_text(&self.w).expect("save"));
        d.on(setup);
        for (op, _) in model::named_entities(&d.w).into_iter().filter(|(_, e)| model::is_operation(&d.w, e)) {
            if op != format!("Op{setup}") {
                d.h.execute(&d.w, DeleteOperation::new(&d.w, &op).expect("delete"));
            }
        }
        d.h.execute(&d.w, GenerateOperation::new(&d.w, &format!("Op{setup}")).expect("generate"));
        let text = posting::post_setup_unwritten(&d.w).expect("the post").program;
        let mut out: Vec<String> = Vec::new();
        for word in text.split_whitespace().filter(|w| w.starts_with(['S', 'F']) && w[1..].starts_with(|c: char| c.is_ascii_digit())) {
            if !out.iter().any(|w| w == word) {
                out.push(word.to_owned());
            }
        }
        out
    }

    fn open(text: &str) -> Self {
        let w = new_world();
        project::open(&w, text).expect("open");
        Self { w, h: History::default() }
    }
}

fn name(setup: usize) -> String {
    format!("Setup{setup}")
}

fn version(text: &str) -> u64 {
    serde_json::from_str::<Value>(text).expect("json")["version"].as_u64().expect("a version")
}

/// The job of the issue: three setups on one block of brass. The first stock is deleted and
/// made again, and steel is picked on it.
#[test]
fn a_block_that_is_made_again_gives_its_material_to_each_setup_on_it() {
    let mut d = Doc::with(3, STEEL, BRASS);
    for setup in 2..=3 {
        d.source(setup, StockSource::FromPrevious);
    }
    for setup in 1..=3 {
        assert_eq!(d.words(setup), GENERAL, "brass in Setup{setup}");
    }
    d.delete_stock(1);
    d.on(1);
    d.stock();
    d.material(1, STEEL);
    for setup in 1..=3 {
        assert_eq!((d.reads(setup), d.words(setup)), (STEEL, LOWERED.map(str::to_owned).to_vec()), "Setup{setup}");
    }
}

/// A new setup without a datum has no block of its own: the program and the check of the chip
/// load have the steel of the stock that it takes over, also after save and open.
#[test]
fn a_setup_without_a_block_reads_the_stock_that_it_takes_over() {
    let mut d = Doc::new(1);
    d.material(1, STEEL);
    d.setup(None);
    d.source(2, StockSource::FromPrevious);
    d.on(2);
    d.face(2);
    assert!(setup::stock_entity(&d.w, Some("Setup2")).is_none());
    assert_eq!((d.reads(2), d.words(2)), (STEEL, IN_STEEL.map(str::to_owned).to_vec()));
    let again = Doc::open(&project::save_text(&d.w).expect("save"));
    assert_eq!((again.reads(2), again.words(2)), (STEEL, IN_STEEL.map(str::to_owned).to_vec()));
    d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op2", &json!({ "feed": 3000.0 })).expect("typed"));
    let op = model::find_by_name(&d.w, "Op2").and_then(|e| model::operation_of(&d.w, &e)).expect("operation");
    let t = model::find_by_name(&d.w, "T").and_then(|e| model::tool_of(&d.w, &e)).expect("tool");
    let said = chip_pair::problem(&d.w, "Op2", &op, &t, 1500.0);
    assert!(said.as_ref().is_some_and(|p| p.contains("mm/tooth")), "{said:?}");
}

/// Setup2 takes over the brass of Setup1 and goes back to its own steel. Its word was never
/// touched. The feeds never go up on the way, and undo gives each of them back.
#[test]
fn a_setup_that_goes_back_to_its_own_stock_has_its_own_material() {
    let mut d = Doc::new(2);
    d.material(1, BRASS);
    d.material(2, STEEL);
    let way = [
        (StockSource::Own, STEEL, IN_STEEL),
        (StockSource::FromPrevious, BRASS, ["S4000", "F300.", "F120."]),
        // The feed per tooth that ran in brass: under the F120 of the row.
        (StockSource::Own, STEEL, ["S1500", "F112.", "F45."]),
    ];
    for (i, (source, material, words)) in way.into_iter().enumerate() {
        if i > 0 {
            d.source(2, source);
        }
        assert_eq!((d.reads(2), d.words(2)), (material, words.map(str::to_owned).to_vec()));
    }
    for (_, material, words) in way.into_iter().rev().skip(1) {
        d.h.undo(&d.w);
        assert_eq!((d.reads(2), d.words(2)), (material, words.map(str::to_owned).to_vec()), "undo");
    }
}

/// Two setups on one block, from brass to steel by each way that names no material. The start
/// feed never meets the slow speed of steel.
#[test]
fn a_block_goes_through_delete_make_again_undo_save_and_open() {
    let mut d = Doc::with(2, STEEL, BRASS);
    d.source(2, StockSource::FromPrevious);
    let both = |d: &Doc| (d.words(1), d.words(2));
    let (steel, brass) = (LOWERED.map(str::to_owned).to_vec(), GENERAL.map(str::to_owned).to_vec());
    let before = both(&d);
    assert_eq!((d.reads(1), d.reads(2)), (BRASS, BRASS));
    assert_eq!(before, (brass.clone(), brass));
    d.delete_stock(1);
    d.on(1);
    d.stock();
    assert_eq!((d.reads(1), d.reads(2), both(&d)), (STEEL, STEEL, (steel.clone(), steel.clone())), "the material of the document");
    d.material(1, STEEL);
    let again = Doc::open(&project::save_text(&d.w).expect("save"));
    assert_eq!(both(&again), (steel.clone(), steel.clone()));
    // The delete, two times the active setup, the stock and the pick.
    for _ in 0..5 {
        d.h.undo(&d.w);
    }
    assert_eq!((d.reads(1), d.reads(2), both(&d)), (BRASS, BRASS, before));
    for _ in 0..5 {
        d.h.redo(&d.w);
    }
    assert_eq!((d.reads(1), d.reads(2), both(&d)), (STEEL, STEEL, (steel.clone(), steel)));
}

/// A path that was made for another feed is out of date.
#[test]
fn a_path_of_the_other_material_is_out_of_date() {
    let mut d = Doc::with(2, None, BRASS);
    d.material(1, STEEL);
    d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op2").expect("generate"));
    let has_path = |d: &Doc| model::find_by_name(&d.w, "Op2").and_then(|e| model::operation_of(&d.w, &e)).is_some_and(|op| op.stamp.is_some());
    assert!(has_path(&d));
    d.source(2, StockSource::FromPrevious);
    assert!(!has_path(&d));
}

/// A project of before in which the setup that takes over runs another material opens with it,
/// posts the same program. The next pick gives both one material.
#[test]
fn a_project_of_before_posts_the_same_program() {
    for own in [STEEL, None] {
        let mut d = Doc::new(2);
        d.material(1, if own.is_none() { STEEL } else { BRASS });
        if own.is_some() {
            d.material(2, own);
        }
        let (first, before) = (d.reads(1), d.words(2));
        assert_eq!(before, if own.is_some() { IN_STEEL } else { GENERAL });
        // What an older build wrote: the setup takes over, and its own stock has its own word.
        let mut file: Value = serde_json::from_str(&project::save_text(&d.w).expect("save")).expect("json");
        let setup = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Setup2").expect("Setup2");
        setup["setup"]["stock_source"] = json!("from_previous");
        let mut d = Doc::open(&file.to_string());
        assert_eq!((d.reads(1), d.reads(2), d.words(2)), (first, own, before.clone()), "it posts what it posted");
        assert!(stock_material::keeps_its_own(&d.w, Some("Setup2")));
        // The next save says it, so an older build does not take the word away.
        let text = project::save_text(&d.w).expect("save");
        assert!(text.contains("\"block_material\": false") && version(&text) == u64::from(project::BLOCK_MATERIAL_PROJECT_VERSION));
        let again = Doc::open(&text);
        assert_eq!((again.reads(1), again.reads(2), again.words(2)), (first, own, before.clone()));
        d.material(1, first);
        assert_eq!((d.reads(1), d.reads(2)), (first, first), "a pick of the same material counts");
        d.h.undo(&d.w);
        assert_eq!((d.reads(1), d.reads(2), d.words(2)), (first, own, before));
        // Another way to one material: the setup goes to its own stock and takes the block again.
        d.source(2, StockSource::Own);
        d.source(2, StockSource::FromPrevious);
        assert_eq!((d.reads(1), d.reads(2)), (first, first));
    }
}

/// Only a file from which an older build would read another material has the new version.
#[test]
fn only_a_file_that_reads_otherwise_before_has_the_new_version() {
    let newest = u64::from(project::BLOCK_MATERIAL_PROJECT_VERSION);
    let mut d = Doc::new(2);
    d.material(1, BRASS);
    let plain = version(&project::save_text(&d.w).expect("save"));
    assert!(plain < newest);
    d.material(2, BRASS);
    d.source(2, StockSource::FromPrevious);
    assert_eq!(version(&project::save_text(&d.w).expect("save")), plain, "both readings are brass");
    let counts = |active: usize, d: &mut Doc| {
        d.on(active);
        SetStockMaterial::new(&d.w, STEEL).expect("steel").seeded()
    };
    assert_eq!((counts(1, &mut d), counts(2, &mut d)), (2, 2), "an agent hears of both operations");
    d.material(1, STEEL);
    let text = project::save_text(&d.w).expect("save");
    assert!(version(&text) == newest && text.contains("block_material"));
    assert_eq!(Doc::open(&text).reads(2), STEEL);
}

#[path = "stock_one_block/doors.rs"]
mod doors;
#[path = "stock_one_block/seeds_and_holds.rs"]
mod seeds_and_holds;
#[path = "stock_one_block/kept.rs"]
mod kept;
#[path = "stock_one_block/random_commands.rs"]
mod random_commands;
