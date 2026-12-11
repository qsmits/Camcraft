//! #6594 (S1b): a STEP model's B-rep face table rides the project file under
//! the optional key `brep_faces`, with no version step. It saves and loads
//! equal; a key that does not read, does not tile the facets or has a vertex
//! off its face is dropped with a note and the file still opens; a file
//! without the key opens as before; an older reader ignores the key; and the
//! undo and redo of an update and of a delete keep the table the file holds.
//! Provenance: our own pins over our own laws; the fixture is `box.step`.

use std::path::Path;
use std::sync::Arc;

use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use camcraft_app::brep_faces;
use camcraft_app::commands::{DeleteEntity, DuplicateModel, History, ImportModel, UpdateModel};
use camcraft_app::geometry::brep_faces::BrepFaces;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::project;
use camcraft_app::world::new_world;

const PART: &str = "part";

fn box_import(name: &str) -> ImportModel {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/box.step");
    ImportModel::new(&path).expect("box.step imports").renamed(name)
}

fn box_world() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, box_import(PART));
    (world, history)
}

fn saved(world: &World, tag: &str) -> Value {
    let path = std::env::temp_dir().join(format!("camcraft-6594-{tag}-{}.camproj", std::process::id()));
    project::save(world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read back");
    let _ = std::fs::remove_file(&path);
    serde_json::from_str(&text).expect("json")
}

fn row<'a>(doc: &'a mut Value, name: &str) -> &'a mut Value {
    doc["entities"]
        .as_array_mut()
        .and_then(|rows| rows.iter_mut().find(|r| r["name"] == name))
        .expect("the row")
}

fn opened(doc: &Value) -> World {
    let world = new_world();
    project::open(&world, &serde_json::to_string(doc).expect("json")).expect("the project opens");
    world
}

fn table(world: &World, name: &str) -> Option<Arc<BrepFaces>> {
    brep_faces::of(world, &model::find_by_name(world, name)?)
}

fn facet_count(world: &World, name: &str) -> Option<usize> {
    let entity = model::find_by_name(world, name)?;
    model::facets_of(world, &entity).map(|f| f.len())
}

#[test]
fn the_table_saves_and_loads_equal() {
    let (world, _history) = box_world();
    let original = table(&world, PART).expect("the import landed a table");
    let mut doc = saved(&world, "equal");
    let key = row(&mut doc, PART).get("brep_faces").cloned().expect("the table is saved under its key");
    assert!(key["faces"].as_array().is_some_and(|f| f.len() == 6), "the box has six faces");
    let fresh = opened(&doc);
    let loaded = table(&fresh, PART).expect("the table loads with the facets");
    assert_eq!(*loaded, *original, "the loaded table equals the saved table");
    assert_eq!(saved(&fresh, "equal-again")["entities"], doc["entities"], "a second save writes the same rows");
}

#[test]
fn a_key_that_does_not_read_is_dropped_and_the_file_opens() {
    let (world, _history) = box_world();
    let doc = saved(&world, "corrupt");
    let good = doc["entities"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["name"] == PART))
        .map(|r| r["brep_faces"].clone())
        .expect("key");
    let mut no_ranges = good.clone();
    no_ranges.as_object_mut().expect("object").remove("ranges");
    let mut bad_tag = good.clone();
    bad_tag["faces"][0]["surface"] = json!({ "type": "torus_of_doom" });
    let mut past_u32 = good.clone();
    past_u32["ranges"][0][2] = json!(5_000_000_000_u64);
    let cases = [
        ("a string", json!("brep")),
        ("a number", json!(7)),
        ("unknown shape", json!({ "faces": [] })),
        ("missing ranges", no_ranges),
        ("unknown surface type", bad_tag),
        ("face past u32", past_u32),
    ];
    for (case, bad) in cases {
        let mut d = doc.clone();
        row(&mut d, PART)["brep_faces"] = bad;
        let fresh = opened(&d);
        assert!(table(&fresh, PART).is_none(), "{case}: dropped, never trusted");
        assert_eq!(facet_count(&fresh, PART), Some(12), "{case}: the model loads as before");
    }
}

#[test]
fn a_table_that_does_not_tile_or_fit_the_facets_is_dropped_at_load() {
    let (world, _history) = box_world();
    let doc = saved(&world, "check");
    let mut cases: Vec<(&str, Value)> = Vec::new();
    let key = |d: &Value| d["entities"].as_array().and_then(|r| r.iter().find(|r| r["name"] == PART)).map(|r| r["brep_faces"].clone()).expect("key");
    let good = key(&doc);
    let mut short = good.clone();
    short["ranges"].as_array_mut().expect("ranges").pop();
    cases.push(("ranges cut short", short));
    let mut gap = good.clone();
    gap["ranges"][0][1] = json!(0);
    cases.push(("an empty range", gap));
    let mut face_out = good.clone();
    face_out["ranges"][0][2] = json!(99);
    cases.push(("a range names a face not in the table", face_out));
    let mut edge_out = good.clone();
    edge_out["faces"][0]["edges"] = json!([9999]);
    cases.push(("a face names an edge not in the table", edge_out));
    // Move the plane of face 0 half a millimetre off its facets: tiles still, vertices do not fit.
    let mut off = good.clone();
    let face = good["faces"][0]["surface"].clone();
    assert_eq!(face["type"], "plane", "face 0 of the box is a plane");
    let origin = face["origin"].as_array().expect("origin").iter().map(|v| v.as_f64().expect("number") + 0.5).collect::<Vec<_>>();
    off["faces"][0]["surface"]["origin"] = json!(origin);
    cases.push(("a plane half a millimetre off its facets", off));
    for (case, bad) in cases {
        let mut d = doc.clone();
        row(&mut d, PART)["brep_faces"] = bad;
        let fresh = opened(&d);
        assert!(table(&fresh, PART).is_none(), "{case}: dropped at load");
        assert_eq!(facet_count(&fresh, PART), Some(12), "{case}: the model still opens");
    }
    // The untouched key still loads: the cases above fail for their own reason.
    assert!(table(&opened(&doc), PART).is_some());
}

#[test]
fn a_table_for_other_facets_is_dropped_at_load() {
    // The table of the box on a model of another size: the ranges tile 12
    // facets, but the vertices are not on the planes.
    let (world, _history) = box_world();
    let mut doc = saved(&world, "other");
    let key = row(&mut doc, PART)["brep_faces"].clone();
    let big = new_world();
    let mut history = History::default();
    history.execute(&big, ImportModel::from_mesh(PART, cube(Point3::ZERO, Point3::new(200.0, 300.0, 400.0))));
    let mut plain = saved(&big, "other-plain");
    assert!(row(&mut plain, PART).get("brep_faces").is_none(), "a plain mesh saves no key");
    row(&mut plain, PART)["brep_faces"] = key;
    let fresh = opened(&plain);
    assert_eq!(facet_count(&fresh, PART), Some(12));
    assert!(table(&fresh, PART).is_none(), "a table never speaks for facets it does not fit");
}

#[test]
fn an_old_file_without_the_key_opens_unchanged() {
    let (world, _history) = box_world();
    let mut doc = saved(&world, "old");
    let had = row(&mut doc, PART).as_object_mut().expect("row").remove("brep_faces");
    assert!(had.is_some(), "the file had the key before it was removed");
    let fresh = opened(&doc);
    assert_eq!(facet_count(&fresh, PART), Some(12), "the model opens");
    assert!(table(&fresh, PART).is_none(), "and has no table");
    assert!(row(&mut saved(&fresh, "old-again"), PART).get("brep_faces").is_none(), "no table, no key on the next save");
}

#[test]
fn a_model_without_a_table_saves_no_key() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh(PART, cube(Point3::ZERO, Point3::new(2.0, 3.0, 4.0))));
    assert!(row(&mut saved(&world, "plain"), PART).get("brep_faces").is_none());
}

/// An older build has no `brep_faces` field, so for it the key is an unknown
/// key of the entity row. We cannot run an older build here. The nearest
/// honest check: this build opens a file whose rows carry keys it does not
/// know (so `EntityDto` does not deny unknown keys), and a file with the key
/// removed - the older build's view of the same file - opens to the same
/// facets.
#[test]
fn an_older_reader_ignores_the_key() {
    let (world, _history) = box_world();
    let mut doc = saved(&world, "older");
    row(&mut doc, PART)["a_key_of_a_later_build"] = json!({ "any": ["shape"] });
    let unknown = opened(&doc);
    assert_eq!(facet_count(&unknown, PART), Some(12), "an unknown key on an entity row does not refuse the file");
    let mut older_view = doc.clone();
    let removed = row(&mut older_view, PART).as_object_mut().expect("row").remove("brep_faces");
    assert!(removed.is_some());
    let older = opened(&older_view);
    let (a, b) = (model::find_by_name(&unknown, PART).expect("part"), model::find_by_name(&older, PART).expect("part"));
    assert_eq!(model::facets_of(&unknown, &a).as_deref(), model::facets_of(&older, &b).as_deref(), "the key changes no facet");
}

#[test]
fn undo_and_redo_keep_the_table_a_file_holds() {
    let (world, _history) = box_world();
    let doc = saved(&world, "undo");
    let world = opened(&doc);
    let mut history = History::default();
    let first = table(&world, PART).expect("loaded table");
    let key = |w: &World, tag: &str| row(&mut saved(w, tag), PART).get("brep_faces").cloned();
    assert_eq!(key(&world, "undo-0"), row(&mut doc.clone(), PART).get("brep_faces").cloned());

    // A delete and its undo.
    history.execute(&world, DeleteEntity::new(&world, PART).expect("delete"));
    assert!(table(&world, PART).is_none());
    assert!(history.undo(&world));
    assert!(Arc::ptr_eq(&first, &table(&world, PART).expect("back")), "the undo of a delete brings the loaded table back");
    assert!(key(&world, "undo-1").is_some(), "and it saves again");
    assert!(history.redo(&world));
    assert!(table(&world, PART).is_none());
    assert!(history.undo(&world));
    assert!(Arc::ptr_eq(&first, &table(&world, PART).expect("back again")));

    // An update to a new table, its undo and its redo.
    let fresh = box_import(PART);
    let (mesh, new_table) = (fresh.mesh.clone(), fresh.brep_faces.clone());
    history.execute(&world, UpdateModel::new(&world, PART, mesh).expect("update").with_brep_faces(new_table));
    let second = table(&world, PART).expect("the update lands its table");
    assert!(!Arc::ptr_eq(&first, &second));
    assert!(history.undo(&world));
    assert!(Arc::ptr_eq(&first, &table(&world, PART).expect("old")), "undo: the loaded table");
    assert_eq!(key(&world, "undo-2"), key(&opened(&doc), "undo-3"));
    assert!(history.redo(&world));
    assert!(Arc::ptr_eq(&second, &table(&world, PART).expect("new")), "redo: the new table");

    // A duplicate of a loaded model carries the table, and the copy saves it.
    history.execute(&world, DuplicateModel::new(&world, PART, Some("copy")).expect("duplicate"));
    assert!(table(&world, "copy").is_some());
    assert!(row(&mut saved(&world, "undo-4"), "copy").get("brep_faces").is_some(), "the copy saves the key");
}
