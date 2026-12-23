//! Flow slice 53b (#538 x #539): a die's tabs together with skims over
//! MCP - accepted, generated and undone in steps; a punch held by two
//! tabs with skims is refused by name (R1) and changes nothing.

use super::*;

/// Synthetic: the rough, the cut-off (the rough's wire and gap) and a skim.
const TABS_TABLE: &str = r#"[
    { "id": "C110", "name": "rough", "gap": 0.04, "wire_diameter": 0.25, "role": "rough" },
    { "id": "C120", "name": "cut-off", "gap": 0.04, "wire_diameter": 0.25, "role": "rough" },
    { "id": "S21", "name": "skim", "gap": 0.02, "wire_diameter": 0.25, "role": "skim" }
]"#;

fn tabs_job() -> Client {
    let dir = tmp_dir("tabs-skims");
    let mut v: Value = serde_json::from_str(WIRE).expect("template json");
    v["edm"]["conditions"] = serde_json::from_str(TABS_TABLE).expect("conditions json");
    let mch = dir.join("wire.mch");
    std::fs::write(&mch, v.to_string()).expect("write mch");
    let stl = dir.join("slug.stl");
    write_stl(&prism(&rounded_rect(20.0, 10.0, 2.0, 8)), &stl);
    let mut c = Client { server: Server::new(), next: 1 };
    c.ok("load_machine", json!({ "path": mch.display().to_string() }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("add_tool", json!({ "catalog": "EDM-W025", "holder": "none" }));
    c
}

fn wire(c: &mut Client) -> Value {
    c.ok("get_job", json!({}))["operations"][0]["params"]["wire_contour"].clone()
}

#[test]
fn a_die_takes_tabs_with_skims_over_mcp_and_undoes_them() {
    let mut c = tabs_job();
    c.ok("add_operation", wire_args("C110"));
    let tabs = json!({ "count": 2, "width": 1.0, "at": [[0.0, 10.0], [0.0, -10.0]], "cutoff_condition": "C120" });
    c.ok("edit_operation", json!({ "name": "W", "params": { "tabs": tabs, "capture": false } }));
    c.ok("edit_operation", json!({ "name": "W", "params": { "skims": [{ "condition": "S21" }] } }));
    assert_eq!(wire(&mut c)["skims"], json!([{ "condition": "S21" }]));
    let g = c.ok("generate", json!({ "name": "W" }));
    assert!(g["generated"].is_array(), "{g}");

    // A punch held by two tabs with skims is refused by name (R1, flow
    // 53c), and nothing changes.
    let patch = json!({ "name": "W", "params": { "side": "punch", "picks": { "start": [[-30.0, 0.0]] } } });
    let why = c.refused("edit_operation", patch);
    assert!(why.contains("a punch held by 2 tabs is stated with 1 skim pass(es)"), "{why}");
    assert_eq!(wire(&mut c)["side"], json!("die"));

    // Undo walks back to the tabbed die without skims; the tabs stay.
    let mut undone = 0;
    while !wire(&mut c)["skims"].is_null() {
        c.ok("undo", json!({}));
        undone += 1;
        assert!(undone < 6, "undo never took the skims away");
    }
    assert_eq!(wire(&mut c)["tabs"]["cutoff_condition"], json!("C120"));
    for _ in 0..undone {
        c.ok("redo", json!({}));
    }
    assert_eq!(wire(&mut c)["skims"], json!([{ "condition": "S21" }]));
}
