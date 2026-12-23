//! A material stated after an operation exists moves the numbers that
//! operation took from its tool (the UI flow's tool seed, flow slice 12d,
//! #7910) to the tool's row for the new material, as it moves the plain
//! seed's numbers; a number the user typed stays. Each test prints the
//! numbers before and after.
//!
//! Gate map: covers app::cutting_rows (reseeded_params), app::operation
//! (seed_for_tool, tool_seeded), app::commands (SetStockMaterial).
//!
//! Provenance: our own tests over our own commands; the tools are catalog
//! entries with one stated mild steel row.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, History, SetStock, SetStockMaterial};
use camcraft_app::cutting;
use camcraft_app::cutting_rows::steps_mut;
use camcraft_app::model;
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;

/// The steel row of the reader's case: S1500 F120, 1.0 mm per level.
const STEEL: CuttingRow = CuttingRow { stepdown: Some(1.0), ..CuttingRow::plain(Some(WorkMaterial::MildSteel), 1500.0, 120.0) };

fn tool(name: &str) -> Tool {
    let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog entry");
    Tool { cutting: vec![STEEL], ..t }
}

/// A test of an operation's kind.
type Is = fn(&OpParams) -> bool;

fn kind(is: Is) -> usize {
    (0..KindInfo::ALL.len()).find(|&i| is(&seed_params(i))).expect("the kind")
}

fn params(w: &World, op: &str) -> OpParams {
    model::find_by_name(w, op).and_then(|e| model::operation_of(w, &e)).expect("op").params
}

/// (feed, stepdown, stepover) of `p`.
fn numbers(p: &OpParams) -> (Option<f64>, Option<f64>, Option<f64>) {
    let mut p = p.clone();
    let feed = cutting::feed_of(&p);
    let (d, o) = steps_mut(&mut p);
    (feed, d.map(|v| *v), o.map(|v| *v))
}

/// A document with `tool`, a stock, and one operation of `kind` made the
/// way the app makes a new operation (its tool's seed), before any
/// material is stated; `edit` changes it as a user would.
fn made(tool_name: &str, kind: usize, edit: impl FnOnce(&mut OpParams)) -> (World, History) {
    let w = new_world();
    let mut h = History::default();
    let t = tool(tool_name);
    h.execute(&w, AddTool::new(&w, "T", t.clone()).expect("tool"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let mut p = seed_params(kind);
    seed_for_tool(&w, &mut p, &t);
    edit(&mut p);
    h.execute(&w, CreateOperation::new(&w, "Op1", "T", SrcRef::Stock, p).expect("op"));
    (w, h)
}

fn steel_after(tool_name: &str, kind: usize, edit: impl FnOnce(&mut OpParams)) -> (OpParams, OpParams) {
    let (w, mut h) = made(tool_name, kind, edit);
    let before = params(&w, "Op1");
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel stock"));
    let after = params(&w, "Op1");
    eprintln!("before {:?} -> after steel {:?}", numbers(&before), numbers(&after));
    (before, after)
}

#[test]
fn a_tool_seeded_face_pocket_contour_and_adaptive_take_the_steel_row_step() {
    let kinds: [(&str, Is); 4] = [
        ("Face", |p| matches!(p, OpParams::Face { .. })),
        ("Pocket", |p| matches!(p, OpParams::Pocket { .. })),
        ("Contour", |p| matches!(p, OpParams::Contour { .. })),
        ("Adaptive", |p| matches!(p, OpParams::Adaptive2D { .. })),
    ];
    for (name, is) in kinds {
        let (before, after) = steel_after("EM-0600-4FL", kind(is), |_| {});
        let (b, a) = (numbers(&before), numbers(&after));
        assert_ne!(b.1, Some(1.0), "{name}: the tool's seed is not the row's step already: {b:?}");
        assert_eq!(a.0, Some(120.0), "{name}: the steel row's feed: {a:?}");
        assert_eq!(a.1, Some(1.0), "{name}: the steel row's 1.0 mm per level, not the tool's seed {b:?}: {a:?}");
        assert_eq!(a.2, b.2, "{name}: the row states no stepover, so it stays: {a:?}");
    }
}

#[test]
fn a_tool_seeded_drill_takes_the_steel_row_feed_and_keeps_its_peck() {
    let (before, after) = steel_after("DR-0600", kind(|p| matches!(p, OpParams::Drill { .. })), |_| {});
    let (OpParams::Drill { feed: bf, peck: bp, .. }, OpParams::Drill { feed: af, plunge_feed: ap, peck: pk, .. }) = (&before, &after) else {
        panic!("a drill");
    };
    eprintln!("drill feed {bf} -> {af}, plunge {ap}, peck {bp} -> {pk}");
    assert!((af - 120.0).abs() < 1e-9 && (ap - 120.0).abs() < 1e-9, "the steel row's feed: {af} / {ap}");
    assert!((bp - pk).abs() < 1e-9, "no row states a peck: the tool's {bp} stays: {pk}");
}

#[test]
fn a_typed_step_stays_when_the_material_moves_the_feed() {
    // A typed step that no seed proposes stays. (A typed number equal to a
    // seed cannot be told from the seed: the document stores no mark for
    // it - docs/decisions/8143-stock-material.md.)
    let (_, after) = steel_after("EM-0600-4FL", kind(|p| matches!(p, OpParams::Pocket { .. })), |p| {
        if let OpParams::Pocket { stepdown, .. } = p {
            *stepdown = 2.2;
        }
    });
    let a = numbers(&after);
    assert_eq!(a.1, Some(2.2), "the typed 2.2 mm stays: {a:?}");
    assert_eq!(a.0, Some(120.0), "the seeded feed still moves: {a:?}");
}
