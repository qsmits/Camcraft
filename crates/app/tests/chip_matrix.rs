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

/// S2 without a silent gap (coordinator, 23 Dec): on generated paths with
/// each entry - a plunge, a ramp, a helix, a lead-in after a rapid to a
/// linked level - every feed move belongs to a row the check judges on that
/// path. Entry feeds of their own make each number tell its row.
#[test]
fn every_feed_move_of_a_generated_path_belongs_to_a_judged_row() {
    use camcraft_app::commands::GenerateOperation;
    use camcraft_app::machining3d::Entry3D;
    use camcraft_app::operation::{Height, OpParams};
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog tool");
    let mut gaps = Vec::new();
    for kind in ["2D Pocket", "2D Adaptive", "2D Contour"] {
        for entry in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix] {
            let w = new_world();
            let mut h = History::default();
            h.execute(&w, AddTool::new(&w, "EM", tool.clone()).expect("tool"));
            h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
            // A Contour runs around a part (and its lead-in follows a rapid to each level).
            let part = camcraft_app::geometry::cube(camcraft_app::geometry::Point3::new(-15.0, -15.0, 0.0), camcraft_app::geometry::Point3::new(15.0, 15.0, 20.0));
            h.execute(&w, camcraft_app::commands::ImportModel::from_mesh("part", part));
            let src = if kind == "2D Contour" { SrcRef::Entity("part".into()) } else { SrcRef::Stock };
            let k = KindInfo::ALL.iter().position(|i| i.label == kind).expect("kind");
            let mut p = seed_params(k);
            seed_for_tool(&w, &mut p, &tool);
            match &mut p {
                OpParams::Pocket { feed, plunge_feed, entry: e, top_z, bottom_z, .. } | OpParams::Adaptive2D { feed, plunge_feed, entry: e, top_z, bottom_z, .. } => {
                    (*feed, *plunge_feed, *e) = (200.0, 60.0, entry);
                    (*top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(16.0));
                }
                OpParams::Contour { feed, plunge_feed, .. } => (*feed, *plunge_feed) = (200.0, 60.0),
                _ => {}
            }
            if let Some(l) = p.links_mut() {
                (l.approach.ramp_feed, l.approach.plunge_feed, l.approach.lead_feed_pct) = (150.0, 70.0, 50.0);
            }
            h.execute(&w, CreateOperation::new(&w, "Op1", "EM", src, p).expect("op"));
            if let Err(e) = GenerateOperation::new(&w, "Op1").map(|g| h.execute(&w, g)) {
                gaps.push(format!("{kind} {entry:?}: does not generate: {e}"));
                continue;
            }
            let e = model::find_by_name(&w, "Op1").expect("op");
            let (Some(op), Some(t)) = (model::operation_of(&w, &e), model::toolpath_of(&w, &e)) else { continue };
            let odd = chip_pair::feeds::unjudged(&op.params, &t.path);
            let judged: Vec<(&str, f64)> = chip_pair::feeds::posted_on(&op.params, Some(&t.path)).iter().map(|f| (f.what, f.feed)).collect();
            eprintln!("{kind} {entry:?}: judged {judged:?}");
            if !odd.is_empty() {
                gaps.push(format!("{kind} {entry:?}: feed moves at {odd:?} belong to no judged row ({judged:?})"));
            }
        }
    }
    assert!(gaps.is_empty(), "{gaps:#?}");
}
