//! Flow slice 53c-2 (#538 x #539): a punch held by one tab with two
//! skims over MCP - accepted, generated, refused at the post by name
//! (no proven stop before the tab cut) with no file written, and undone
//! in steps; a second tab with skims is refused by name (R1) and
//! changes nothing.

use super::*;

/// The synthetic wire EDM with its EDM codes, so the generic ISO post
/// reaches the tab cut.
const FIXTURE: &str = include_str!("../edm/wire-iso-fixture.mch");

/// Synthetic: the rough, the cut-off (the rough's wire and gap) and two skims.
const PUNCH_TABLE: &str = r#"[
    { "id": "C110", "name": "rough", "gap": 0.04, "wire_diameter": 0.25, "role": "rough" },
    { "id": "C120", "name": "cut-off", "gap": 0.04, "wire_diameter": 0.25, "role": "rough" },
    { "id": "S21", "name": "skim", "gap": 0.02, "wire_diameter": 0.25, "role": "skim" },
    { "id": "S31", "name": "finish", "gap": 0.01, "wire_diameter": 0.25, "role": "finish" }
]"#;

fn punch_job() -> Client {
    let dir = tmp_dir("punch-shuttle");
    let mut v: Value = serde_json::from_str(FIXTURE).expect("fixture json");
    v["edm"]["conditions"] = serde_json::from_str(PUNCH_TABLE).expect("conditions json");
    let mch = dir.join("wire.mch");
    std::fs::write(&mch, v.to_string()).expect("write mch");
    let stl = dir.join("punch.stl");
    write_stl(&prism(&[(20.0, 10.0), (-20.0, 10.0), (-20.0, -10.0), (20.0, -10.0)]), &stl);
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
fn a_punch_takes_one_tab_with_two_skims_over_mcp_and_undoes_them() {
    let mut c = punch_job();
    c.ok("add_operation", json!({ "kind": "Wire Contour", "name": "W", "tool": "EDM-W025", "source": "punch",
        "params": { "condition": "C110", "side": "punch", "picks": { "start": [[-2.165, -16.0]] } } }));
    let tab = json!({ "count": 1, "width": 4.0, "at": [[0.0, -10.0]], "cutoff_condition": "C120" });
    c.ok("edit_operation", json!({ "name": "W", "params": { "tabs": tab, "capture": false } }));
    c.ok("edit_operation", json!({ "name": "W", "params": { "skims": [{ "condition": "S21" }, { "condition": "S31" }] } }));
    let g = c.ok("generate", json!({ "name": "W" }));
    assert!(g["generated"].is_array(), "{g}");

    // The post refuses the tab cut by name and writes no file.
    let out = tmp_dir("punch-shuttle-out").join("punch.nc");
    let why = c.refused("post", json!({ "output": out.display().to_string(), "post": "Generic ISO Wire EDM" }));
    assert!(why.contains("this is not yet proven for this control - test it on the machine first"), "{why}");
    assert!(!out.exists(), "a refused post writes no file");

    // A second tab with skims: R1, and nothing changes.
    let two = json!({ "count": 2, "width": 4.0, "at": [[0.0, -10.0], [0.0, 10.0]], "cutoff_condition": "C120" });
    let why = c.refused("edit_operation", json!({ "name": "W", "params": { "tabs": two } }));
    assert!(why.contains("a punch held by 2 tabs is stated with 2 skim pass(es)"), "{why}");
    assert_eq!(wire(&mut c)["tabs"]["count"], json!(1));

    // Undo walks back to the punch with one tab and no skims.
    let mut undone = 0;
    while !wire(&mut c)["skims"].is_null() {
        c.ok("undo", json!({}));
        undone += 1;
        assert!(undone < 6, "undo never took the skims away");
    }
    assert_eq!(wire(&mut c)["tabs"]["count"], json!(1));
    for _ in 0..undone {
        c.ok("redo", json!({}));
    }
    assert_eq!(wire(&mut c)["skims"], json!([{ "condition": "S21" }, { "condition": "S31" }]));
}
