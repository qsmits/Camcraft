//! A program with no part to check against: the post says that the gouge check
//! did not run, and a refusal keeps its own reason.
//! Gate map: covers app::stock_source, app::posting.
//! Provenance: our own fixtures; the Prime Directive's "correct, or visibly
//! refused".

use super::*;
use camcraft_app::commands::DeleteEntity;
use camcraft_app::stock_source::NO_PART;

/// With no part the simulation reads each program as clean: the post says so.
/// A fixture is no part, and a refusal is not covered by the line.
#[test]
fn a_program_with_no_part_says_that_the_gouge_check_did_not_run() {
    use camcraft_app::commands::TagFixture;
    let line = |w: &World| posting::sim_clause(w);
    let world = face_world(true);
    assert_eq!(line(&world).not_judged.as_deref(), Some(NO_PART));
    let path = tmp_nc("no-part");
    let posted = posting::post_setup(&world, &path).expect("the generator checks passed: it posts");
    assert!(posted.not_judged.is_some_and(|l| l.starts_with(NO_PART)));
    let _ = std::fs::remove_file(&path);
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("block", cube(Point3::new(100.0, 0.0, 0.0), Point3::new(120.0, 20.0, 10.0))));
    assert_eq!(line(&world).not_judged, None, "a model is a part");
    history.execute(&world, TagFixture::new(&world, "block", None).expect("tag"));
    assert_eq!(line(&world).not_judged.as_deref(), Some(NO_PART), "a fixture is not");
    let bare = face_world(false);
    let clause = line(&bare);
    assert!(clause.problem.is_some() && !clause.not_judged.unwrap_or_default().contains(NO_PART), "a refusal says its own reason");
}

/// The stock was made from the part, and the Face cuts 1 mm into it: refused.
/// Without the part nothing finds that cut, and the post says it.
#[test]
fn a_cut_into_a_deleted_part_posts_only_with_the_line() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(60.0, 60.0, 20.0))));
    stock_at(&world, &mut history, StockShape::FromModel { source: "part".into() }, Point3::ZERO);
    add_tool(&world, &mut history, "EM-0400-2FL");
    let mut params = face_params();
    if let OpParams::Face { cut_z, .. } = &mut params {
        *cut_z = Height::fixed(19.0);
    }
    history.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, params).expect("create"));
    let post = |tag: &str| {
        let path = tmp_nc(tag);
        let posted = posting::post_setup(&world, &path);
        let _ = std::fs::remove_file(&path);
        posted
    };
    if let Ok(run) = GenerateOperation::new(&world, "Face1") {
        history.execute(&world, run);
    }
    assert!(post("with-part").is_err(), "the cut goes into the part");
    history.execute(&world, DeleteEntity::new(&world, "part").expect("delete"));
    assert!(post("stale").is_err(), "the path is of a part that is gone");
    history.execute(&world, GenerateOperation::new(&world, "Face1").expect("the stock is still there"));
    let posted = post("without-part").expect("posts");
    assert!(posted.not_judged.is_some_and(|l| l.starts_with(NO_PART)));
}

/// One reason is enough: a refusal, and a line that says already that the
/// simulation judged nothing, do not get the line of the missing part too.
#[test]
fn the_line_of_the_missing_part_comes_alone() {
    let world = tilted_world();
    let mut history = History::default();
    history.execute(&world, DeleteEntity::new(&world, "part").expect("delete"));
    history.execute(&world, GenerateOperation::new(&world, "P").expect("the stock is there"));
    let clause = posting::sim_clause(&world);
    let line = clause.not_judged.expect("posed moves are not judged");
    assert!(clause.problem.is_none() && line.contains("posed moves") && !line.contains(NO_PART), "{line}");

    // The one model is raw stock only: refused, and that says it all.
    let raw = new_world();
    history.execute(&raw, ImportModel::from_mesh("casting", cube(Point3::ZERO, Point3::new(60.0, 60.0, 20.0))));
    stock_at(&raw, &mut history, StockShape::FromModel { source: "casting".into() }, Point3::ZERO);
    history.execute(&raw, camcraft_app::commands::SetStockSourceOnly::new(&raw, true).expect("raw stock only"));
    let clause = posting::sim_clause(&raw);
    assert!(clause.problem.is_some_and(|p| p.starts_with("nothing is judged as the part")));
    assert_eq!(clause.not_judged, None);
}
