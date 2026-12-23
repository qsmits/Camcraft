//! The read of #8151 v7 (B1, S4): after our own "Apply suggestion" no chip
//! finding stands - over the shipped mills x work materials x every milling
//! kind that takes them (and the Drill), with the stock's material stated
//! before the operation is made and after it. A cut-down matrix runs in the
//! suite; the whole one (36 mills x 13 materials) is the ignored heavy test.
//! Every case prints only when it fails; a case that cannot be made (a kind
//! that asks for another tool, a tool with no table) is counted, not judged.
//!
//! Gate map: covers app::suggestion_feeds, app::commands::ApplyCuttingData,
//! app::chip_pair (feeds), app::cutting (suggest).
//! Provenance: our own matrix over our own chip table and catalog.

use camcraft_app::commands::{AddTool, ApplyCuttingData, CreateOperation, History, SetStock, SetStockMaterial};
use camcraft_app::operation::{KindInfo, SrcRef, seed_for_tool, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{chip_pair, cutting, model};

/// One case: `Ok(None)` clear, `Ok(Some(why))` a finding, `Err` not made.
fn case(name: &str, tool: &Tool, material: WorkMaterial, kind: usize, first: bool) -> Result<Option<String>, String> {
    let w = new_world();
    let mut h = History::default();
    h.execute(&w, AddTool::new(&w, name, tool.clone()).map_err(|e| e.to_string())?);
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).map_err(|e| e.to_string())?);
    let state = |w: &_, h: &mut History| SetStockMaterial::new(w, Some(material)).map(|c| h.execute(w, c)).map_err(|e| e.to_string());
    if first {
        state(&w, &mut h)?;
    }
    let mut p = seed_params(kind);
    seed_for_tool(&w, &mut p, tool);
    h.execute(&w, CreateOperation::new(&w, "Op1", name, SrcRef::Stock, p).map_err(|e| e.to_string())?);
    if !first {
        state(&w, &mut h)?;
    }
    let apply = ApplyCuttingData::new(&w, "Op1").map_err(|e| format!("apply: {e}"))?;
    h.execute(&w, apply);
    let e = model::find_by_name(&w, "Op1").ok_or("no op")?;
    Ok(chip_pair::of_entity(&w, &e).map(|f| f.message))
}

/// The matrix over `mills` x `materials` x every kind with a chip table; the
/// failures, and how many cases were judged.
fn matrix(mills: &[&str], materials: &[WorkMaterial]) -> (Vec<String>, usize, usize) {
    let tools: Vec<(String, Tool)> = catalog()
        .into_iter()
        .filter(|(n, t)| cutting::tabulated(t.kind) && (mills.is_empty() || mills.contains(n)))
        .map(|(n, t)| (n.to_owned(), t))
        .collect();
    let kinds: Vec<usize> = (0..KindInfo::ALL.len()).filter(|k| !chip_pair::feeds::posted(&seed_params(*k)).is_empty()).collect();
    let (mut bad, mut judged, mut skipped) = (Vec::new(), 0, 0);
    for (name, tool) in &tools {
        for m in materials {
            for k in &kinds {
                for first in [true, false] {
                    match case(name, tool, *m, *k, first) {
                        Ok(None) => judged += 1,
                        Ok(Some(why)) => {
                            judged += 1;
                            bad.push(format!("{name} {} {} (material {}): {why}", m.label(), KindInfo::ALL[*k].label, if first { "first" } else { "last" }));
                        }
                        Err(why) => {
                            skipped += 1;
                            if std::env::var_os("CHIP_MATRIX_WHY").is_some() {
                                eprintln!("not made: {name} {} {}: {why}", m.label(), KindInfo::ALL[*k].label);
                            }
                        }
                    }
                }
            }
        }
    }
    (bad, judged, skipped)
}

#[test]
fn after_apply_suggestion_no_chip_finding_cut_down() {
    let mills = ["EM-0400-2FL", "EM-0600-4FL", "EM-1000-4FL", "BN-0600", "CM-0600-90"];
    let materials = [WorkMaterial::Aluminium6061, WorkMaterial::MildSteel, WorkMaterial::Stainless304, WorkMaterial::Hardwood];
    let (bad, judged, skipped) = matrix(&mills, &materials);
    eprintln!("judged {judged}, not made {skipped}, findings {}", bad.len());
    assert!(judged > 200, "the matrix was reached: {judged} judged, {skipped} not made");
    assert!(bad.is_empty(), "{} findings after our own Apply:\n{}", bad.len(), bad.join("\n"));
}

#[test]
#[ignore = "heavy: every shipped mill x every work material (run with --ignored)"]
fn after_apply_suggestion_no_chip_finding_full_matrix() {
    let (bad, judged, skipped) = matrix(&[], &WorkMaterial::ALL);
    eprintln!("judged {judged}, not made {skipped}, findings {}", bad.len());
    assert!(bad.is_empty(), "{} findings after our own Apply:\n{}", bad.len(), bad.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}
