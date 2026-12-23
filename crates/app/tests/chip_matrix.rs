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
    let judge = |w: &_| model::find_by_name(w, "Op1").and_then(|e| chip_pair::of_entity(w, &e)).map(|f| f.message);
    match ApplyCuttingData::new(&w, "Op1") {
        Ok(apply) => {
            // A shipped tool without a row has the suggestion before that.
            if let Some(why) = tool.cutting.is_empty().then(|| judge(&w)).flatten() {
                return Ok(Some(format!("before Apply: {why}")));
            }
            h.execute(&w, apply);
        }
        Err(e) if e.to_string().contains("already runs the suggestion") => {}
        Err(e) => return Err(format!("apply: {e}")),
    }
    Ok(judge(&w))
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

/// The strict read of #8151 v7 (S2): a tilted operation falls along its
/// TOOL axis, not along world Z. The slots of the legacy tilt project lie
/// on their side or upside down: each still has its plunge judged.
#[test]
fn a_tilted_operation_has_its_plunge_judged_along_the_tool_axis() {
    use camcraft_app::commands::GenerateOperation;
    let w = new_world();
    camcraft_app::project::open(&w, include_str!("fixtures/legacy-tilt-basis.camproj")).expect("the project");
    let mut h = History::default();
    let mut tilted = 0;
    for (name, _) in camcraft_app::setup::operation_order(&w) {
        h.execute(&w, GenerateOperation::new(&w, &name).expect("generate"));
        let e = model::find_by_name(&w, &name).expect("op");
        let (op, t) = (model::operation_of(&w, &e).expect("op"), model::toolpath_of(&w, &e).expect("path"));
        tilted += usize::from(op.params.tilt().is_some());
        let judged: Vec<&str> = chip_pair::feeds::posted_on(&op.params, Some(&t.path)).iter().map(|f| f.what).collect();
        eprintln!("{name}: axis {:?}, judged {judged:?}", t.path.moves.last().and_then(|m| m.axis));
        assert!(judged.contains(&"plunge feed"), "{name}: the entry plunge is not judged: {judged:?}");
        assert_eq!(chip_pair::feeds::unjudged(&op.params, &t.path), Vec::<f64>::new(), "{name}");
    }
    assert!(tilted >= 3, "the fixture has its tilted slots: {tilted}");
}

/// `unjudged` names a move that runs at the number of a row the check
/// dropped, also when that number is under the pass feed.
#[test]
fn a_feed_of_a_dropped_row_is_reported_as_unjudged() {
    use camcraft_app::cl::{Move, MoveKind, Toolpath};
    use camcraft_app::geometry::Point3;
    let k = KindInfo::ALL.iter().position(|i| i.label == "2D Pocket").expect("kind");
    let mut p = seed_params(k);
    if let camcraft_app::operation::OpParams::Pocket { feed, plunge_feed, .. } = &mut p {
        (*feed, *plunge_feed) = (1000.0, 200.0);
    }
    // A level cut at the plunge feed's number: no row of this path judges it.
    let at = |x: f64| Point3::new(x, 0.0, 0.0);
    let path = Toolpath::new(vec![Move::new(MoveKind::Feed, at(0.0), at(5.0), Some(1000.0)), Move::new(MoveKind::Feed, at(5.0), at(9.0), Some(200.0)), Move::new(MoveKind::Feed, at(9.0), at(12.0), Some(700.0))]);
    assert!(!chip_pair::feeds::posted_on(&p, Some(&path)).iter().any(|f| f.what == "plunge feed"), "the plunge row is dropped");
    assert_eq!(chip_pair::feeds::unjudged(&p, &path), vec![200.0], "the dropped row's number is a gap; a slowed pass (700) is not");
}

/// The one feed law and the two feeds of a second pass (the 2D Contour's
/// finish feed, the 3D Finish's boundary feed): unset, as every new
/// operation has them, they follow the suggested F and nothing is over the
/// table; a number the user typed stays, and the check names its row.
#[test]
fn a_finish_or_boundary_feed_follows_the_suggestion_unless_the_user_typed_one() {
    use camcraft_app::operation::OpParams;
    fn second(p: &mut OpParams) -> &mut Option<f64> {
        match p {
            OpParams::Contour { finish, finish_feed, .. } => {
                *finish = Some(camcraft_app::machining2d::ContourFinish::DEFAULT);
                finish_feed
            }
            OpParams::Finish3D { boundary_pass, boundary_feed, .. } => {
                *boundary_pass = true;
                boundary_feed
            }
            other => panic!("no second pass: {other:?}"),
        }
    }
    for (label, mill, row) in [("2D Contour", "EM-0600-4FL", "finish feed"), ("3D Finish", "BN-0600", "boundary feed")] {
        let tool = catalog().into_iter().find(|(n, _)| *n == mill).map(|(_, t)| t).expect("catalog tool");
        let k = KindInfo::ALL.iter().position(|i| i.label == label).expect("kind");
        for typed in [None, Some(9000.0)] {
            let w = new_world();
            let mut h = History::default();
            h.execute(&w, AddTool::new(&w, mill, tool.clone()).expect("tool"));
            h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
            h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel"));
            let mut p = seed_params(k);
            seed_for_tool(&w, &mut p, &tool);
            assert_eq!(*second(&mut p), None, "{label}: a new operation states no {row}");
            *second(&mut p) = typed;
            h.execute(&w, CreateOperation::new(&w, "Op1", mill, SrcRef::Stock, p).expect("op"));
            h.execute(&w, ApplyCuttingData::new(&w, "Op1").expect("a suggestion"));
            let e = model::find_by_name(&w, "Op1").expect("op");
            let mut after = model::operation_of(&w, &e).expect("op").params;
            assert_eq!(*second(&mut after), typed, "{label}: unset stays unset, typed stays typed");
            let found = chip_pair::of_entity(&w, &e).map(|f| f.message);
            eprintln!("{label}, {row} {typed:?}: {found:?}");
            match typed {
                None => assert_eq!(found, None, "{label}"),
                Some(_) => assert!(found.is_some_and(|m| m.contains(row)), "{label}: the typed {row} is named"),
            }
        }
    }
}
