//! The feed of each shipped tool is one that our own checks take: a new
//! operation that nobody changed is not refused for its feed, in any material.
//!
//! Gate map: covers app::chip_pair, app::operation (seed_for_tool, numbers,
//! feed_rating), tools::catalog (`assets/tools/catalog.json`).
//! Provenance: our own tests over our own chip table and catalog.

use camcraft_app::commands::{AddTool, CreateOperation, History, SetStock, SetStockMaterial};
use camcraft_app::operation::{KindInfo, SrcRef, feed_rating, seed_for_tool, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::chip_pair;

#[test]
fn a_new_operation_with_a_shipped_tool_is_never_refused_for_its_feed() {
    let materials: Vec<Option<WorkMaterial>> = [None].into_iter().chain(WorkMaterial::ALL.map(Some)).collect();
    // Of each material: the operations made, those with a warning, those refused.
    let mut counts = vec![(0, 0, 0); materials.len()];
    let mut refused = Vec::new();
    for (name, tool) in catalog() {
        let (w, mut h) = (new_world(), History::default());
        h.execute(&w, AddTool::new(&w, name, tool.clone()).expect("a shipped tool"));
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        // The kinds that the tool cuts, as the first material finds them.
        let mut kinds: Vec<usize> = (0..KindInfo::ALL.len()).collect();
        for (material, (made, warned, stopped)) in materials.iter().zip(&mut counts) {
            if material.is_some() {
                h.execute(&w, SetStockMaterial::new(&w, *material).expect("material"));
            }
            kinds.retain(|&k| {
                let mut p = seed_params(k);
                seed_for_tool(&w, &mut p, &tool);
                CreateOperation::new(&w, KindInfo::ALL[k].label, name, SrcRef::Stock, p).map(|op| h.execute(&w, op)).is_ok()
            });
            if camcraft_app::posting::spins_spindle(tool.kind) {
                *made += kinds.len();
            }
            let said: Vec<String> = chip_pair::problems(&w).into_iter().chain(feed_rating::problems(&w)).collect();
            (*warned, *stopped) = (*warned + chip_pair::warnings(&w).len(), *stopped + said.len());
            refused.extend(said.into_iter().map(|why| format!("{name}: {why}")));
            // The next material has new operations, not these.
            for _ in &kinds {
                h.undo(&w);
            }
        }
    }
    for (material, (made, warned, stopped)) in materials.iter().zip(counts) {
        eprintln!("{}: {made} operations, {warned} with a warning, {stopped} refused", material.map_or("no material", WorkMaterial::label));
        assert!(made > 500, "the kinds were reached: {made}");
    }
    assert!(refused.is_empty(), "{} refused, the first: {:#?}", refused.len(), &refused[..refused.len().min(20)]);
}
