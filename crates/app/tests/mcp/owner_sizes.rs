//! Tool-sized selection in both MCP Detect modes.
//! Gate map: covers app::mcp, app::operation::hole_proposal, app::operation::hole_scan.
//! Provenance: CamCraft’s public plate, thread table and modeled thread records.

use super::*;
use camcraft_app::operation::hole_scan_count;

#[test]
fn detect_by_tool_filters_plate_groups_and_reports_every_size() {
    let mut c = plate();
    let all = c.ok("detect_holes", json!({ "model": "plate" }));
    assert_eq!(all["hole_count"], 14);
    for (tool, count, label) in [
        ("DR-0800", 4, "Ø8.000"),
        ("DR-0550", 8, "Ø5.500"),
        ("DR-0680", 2, "M8"),
        ("TAP-M8", 2, "M8"),
        ("TM-0600-P125", 2, "M8"),
        ("DR-0400", 0, ""),
    ] {
        if !matches!(tool, "DR-0550" | "DR-0800") {
            c.ok("add_tool", json!({ "catalog": tool }));
        }
        let d = c.ok("detect_holes", json!({ "model": "plate", "tool": tool }));
        assert_eq!(d["hole_count"], count, "{tool}");
        let sizes = d["sizes"].as_array().expect("part sizes");
        assert_eq!(sizes.len(), 3);
        for (size, n) in [("Ø5.500", 8), ("Ø8.000", 4), ("M8", 2)] {
            assert!(sizes.iter().any(|s| s["label"] == size && s["count"] == n), "{sizes:?}");
        }
        let groups = d["groups"].as_array().expect("groups");
        if count == 0 {
            assert!(groups.is_empty());
            continue;
        }
        assert_eq!(groups.len(), 1);
        let rows = groups[0]["holes"].as_array().expect("holes");
        assert_eq!(rows.len(), count);
        for hole in rows {
            if label == "M8" {
                assert!(hole.get("modeled_thread").is_some());
            } else {
                assert_eq!(format!("Ø{:.3}", 2.0 * num(hole, "radius")), label);
            }
        }
    }
}

#[test]
fn detect_by_tool_uses_the_m6_record_for_a_non_nominal_minor() {
    // Derive two M6x1 threads from the testdata plate's M8x1.25 helices.
    // Transform facets and scan together. The resulting 5.024 mm opening
    // is outside the 5.000 ± 0.020 drill window, so a size-only match fails.
    use camcraft_app::modeled_threads::{self, ModeledThread};
    let w = new_world();
    let mut h = History::default();
    let import = ImportModel::new(Path::new(PLATE)).unwrap().renamed("plate");
    let mut record = (*import.threads().unwrap()).clone();
    h.execute(&w, import);
    let e = model::find_by_name(&w, "plate").unwrap();
    let mut facets = model::facets_of(&w, &e).unwrap().to_vec();
    for t in &mut facets {
        for p in [&mut t.a, &mut t.b, &mut t.c] {
            p.z *= 0.8;
            for thread in &record.threads {
                let [x, y, _] = thread.found.axis_origin;
                let r = (p.x - x).hypot(p.y - y);
                if (3.0..4.5).contains(&r) {
                    let k = 0.8 - 0.2 / r;
                    p.x = x + (p.x - x) * k;
                    p.y = y + (p.y - y) * k;
                }
            }
        }
    }
    for t in &mut record.threads {
        let mut f = t.found.clone();
        f.axis_origin[2] *= 0.8;
        f.top *= 0.8;
        f.bottom *= 0.8;
        f.pitch_mm = Some(1.0);
        f.major_mm = f.major_mm * 0.8 - 0.4;
        f.minor_mm = f.minor_mm * 0.8 - 0.4;
        *t = ModeledThread::new(t.id, f);
        assert_eq!(t.label, "M6x1");
    }
    model::set_facets(&w, &e, facets.into());
    modeled_threads::set(&w, &e, Some(&record.into()));
    for tool in ["DR-0500", "TAP-M6"] {
        call(&w, &mut h, "add_tool", json!({ "catalog": tool }));
        let d = call(&w, &mut h, "detect_holes", json!({ "model": "plate", "tool": tool }));
        assert_eq!(d["hole_count"], 2, "{tool}");
        assert!(d["sizes"].as_array().unwrap().iter().any(|s| s["label"] == "M6" && s["count"] == 2));
        let g = &d["groups"][0];
        assert!((num(g, "diameter") - 5.0).abs() > 0.02);
        assert!(g["holes"].as_array().unwrap().iter().all(|row| row.get("modeled_thread").is_some()));
    }
}

#[test]
fn the_same_placement_is_recognized_once_across_tool_changes_and_detect_modes() {
    let (w, mut h) = live_plate();
    let scans = hole_scan_count(&w);
    assert!(scans > 0);
    for tool in ["DR-0800", "DR-0550"] {
        call(&w, &mut h, "set_tool", json!({ "operation": "H1", "tool": tool }));
        call(&w, &mut h, "detect_holes", json!({ "model": "plate", "tool": tool }));
        call(&w, &mut h, "detect_holes", json!({ "name": "H1", "tool": tool }));
        assert_eq!(hole_scan_count(&w), scans);
    }
    call(&w, &mut h, "turn_part", json!({ "deg": [0, 0, 90], "pivot": "part_centre" }));
    let d = call(&w, &mut h, "detect_holes", json!({ "model": "plate", "tool": "DR-0800" }));
    assert_eq!(d["hole_count"], 4);
    assert_eq!(hole_scan_count(&w), scans + 1);
}

#[test]
fn a_miss_and_a_bad_tool_leave_the_operation_and_history_alone() {
    let mut c = plate();
    c.ok("add_tool", json!({ "catalog": "DR-0400" }));
    c.ok("add_operation", json!({ "kind": "Drill", "name": "H1", "source": "plate", "tool": "DR-0550" }));
    let original = holes(&mut c, "drill");
    assert_eq!(original.len(), 8);
    let matched = c.ok("detect_holes", json!({ "name": "H1", "tool": "DR-0800" }));
    assert_eq!(matched["holes"], 4);
    let selected = holes(&mut c, "drill");
    assert_eq!(selected.len(), 4);
    let miss = c.ok("detect_holes", json!({ "name": "H1", "tool": "DR-0400" }));
    assert_eq!(miss["status"], "unchanged");
    assert_eq!(miss["holes"], 0);
    assert_eq!(miss["sizes"], matched["sizes"]);
    assert!(miss["message"].as_str().unwrap().contains("No Ø4.000 holes in this part."));
    c.refused("detect_holes", json!({ "name": "H1", "tool": "missing" }));
    assert_eq!(holes(&mut c, "drill"), selected);
    c.ok("undo", json!({}));
    assert_eq!(holes(&mut c, "drill"), original);
}

#[test]
fn only_the_drill_and_finished_tools_for_the_size_match_the_diameter_window() {
    use camcraft_app::operation::hole_proposal::{Sizes, matches_size};
    use camcraft_app::tools::catalog;
    for delta in [-0.020, 0.020, -0.021, 0.021] {
        assert_eq!(matches_size(6.0, 6.0 + delta), delta.abs() <= 0.020);
    }
    let w = new_world();
    let hole = |d: f64| camcraft_app::drilling::Hole {
        xy: camcraft_app::geo2d::Point2::new(0.0, 0.0), radius: d * 0.5,
        entry_z: 10.0, floor_z: 0.0, through: true, stepped: false,
    };
    let holes = [hole(5.0), hole(4.9175), hole(6.0), hole(10.0)];
    let sizes = Sizes::new(&w, None, &camcraft_app::operation::SrcRef::Entity("part".into()), &holes);
    for (name, want) in [
        ("DR-0500", &holes[..2]), ("TAP-M6", &holes[..2]),
        ("RM-0600", &holes[2..3]), ("BR-1000", &holes[3..]),
    ] {
        let (_, tool) = catalog().into_iter().find(|(n, _)| *n == name).unwrap();
        let got = sizes.matching(&tool);
        assert_eq!(got.len(), want.len(), "{name}: {got:?}");
        assert!(want.iter().all(|h| got.contains(h)), "{name}: {got:?}");
    }
    assert!(sizes.rows.iter().any(|r| r.note.as_deref().is_some_and(|n| n.contains("M6: 5.000 mm tap drill"))));
}
