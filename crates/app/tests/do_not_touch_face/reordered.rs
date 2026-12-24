//! Re-export of our own box STL must preserve the geometric top pick and its protection.
//! Gate map: covers app::pick, app::model, app::operation::avoid, app::posting.

use super::{add_face, do_not_touch_support, model, moves, new_world, project, setup_plate_and_tower};
use camcraft_app::commands::{Command, ImportModel};
use camcraft_app::{geometry::feature, pick, posting};
use serde_json::json;
use std::path::Path;

/// Swap the bottom and top quads of the ASCII STL from write_box_stl.
fn reexport(path: &Path) {
    let source = std::fs::read_to_string(path).expect("box STL");
    let mut groups: Vec<_> = source.split_inclusive(" endfacet\n").collect();
    let first = groups[0].strip_prefix("solid box\n").expect("header");
    groups[0] = first;
    groups[..4].rotate_left(2);
    std::fs::write(path, format!("solid box\n{}", groups.concat())).expect("re-export");
}

#[test]
fn reordered_facets_preserve_the_face_under_the_cursor() {
    let dir = do_not_touch_support::tmp_dir("reordered_pick");
    let path = dir.join("box.stl");
    do_not_touch_support::write_box_stl(&path, -6.0, -6.0, 0.0, 6.0, 6.0, 24.0);
    let original = ImportModel::new(&path).expect("first STL");
    let before = pick::feature_graph_shared(&original.mesh().facets);
    let top = before.face_of(2).expect("top").sel.clone();
    assert!(top.is_some());
    reexport(&path);
    let world = new_world();
    ImportModel::new(&path).expect("second STL").apply(&world);
    let (_, facet, at) = pick::first_hit_f(&world, [1.0, 2.0, 40.0], [0.0, 0.0, -1.0], |_| false).expect("top");
    assert!((at[2] - 24.0).abs() < 1e-8 && facet < 2);
    let entity = model::find_by_name(&world, "box").expect("box");
    let tris = model::facets_of(&world, &entity).expect("reordered facets");
    let graph = pick::feature_graph_shared(&tris);
    assert_eq!(graph.face_of(facet).expect("picked face").sel, top);
    let fresh = feature::features_of_facets(&tris);
    let cached = model::features_of(&world, &entity).expect("features");
    assert_eq!(cached.facet_patch, fresh.facet_patch);
    assert_eq!(cached.faces[cached.facet_face[facet] as usize].id, fresh.faces[fresh.facet_face[facet] as usize].id);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn reordered_facets_preserve_generated_clearance_and_live_post_check() {
    let (dir, mut c, _, top, _, _) = setup_plate_and_tower("reordered_avoid");
    let op = add_face(&mut c);
    c.ok("generate", json!({ "name": op }));
    let unguarded = moves(&mut c, &dir, &op);
    c.ok("set_operation_do_not_touch", json!({
        "operation": op, "clearance": 1.5, "picks": [{ "model": "tower", "id": top }]
    }));
    c.ok("generate", json!({ "name": op }));
    let guarded = moves(&mut c, &dir, &op);
    assert_ne!(guarded, unguarded);

    let path = dir.join("tower.stl");
    reexport(&path);
    c.ok("import_model", json!({ "path": path, "name": "tower" }));
    c.ok("generate", json!({ "name": op }));
    let regenerated = moves(&mut c, &dir, &op);

    // Challenge the live gate separately with a path known to cross the tower.
    let world = new_world();
    project::load(&world, &dir.join("read.camproj")).expect("reload");
    let entity = model::find_by_name(&world, &op).expect("Face operation");
    let mut cache = model::toolpath_of(&world, &entity).expect("path");
    cache.path.moves = unguarded;
    entity.entity_view(&world).set(camcraft_app::schema::Toolpath::new(cache.path, cache.warnings));
    let gate = posting::verification_report(&world);
    assert!(gate.problems.iter().any(|p| p.contains("violates 'Do not touch'") && p.contains("tower")),
        "live post gate missed the tower top: {gate:?}");
    let out = dir.join("blocked.nc");
    posting::post_setup(&world, &out).expect_err("post must refuse the crossing");
    assert!(!out.exists());
    assert_eq!(regenerated, guarded, "re-export must leave the protected path unchanged");
    let _ = std::fs::remove_dir_all(dir);
}
