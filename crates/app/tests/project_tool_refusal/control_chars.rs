//! #8000: a tool name with a control character (a line break is one) is
//! refused at each door a name enters by: `AddTool`, MCP `add_tool`, the
//! `.camtools` and JSON library parse, a file import (MCP and
//! `cam.importTools`), a machine tool table, and the project load. Each
//! door says the words of the rename, and none changes the document.
//! Provenance: our own fixtures over our own naming law.

use camcraft_app::commands::{AddTool, History, RenameTool};
use camcraft_app::mcp::Server;
use camcraft_app::project::{self, ProjectError};
use camcraft_app::tool_library::parse_tool_library;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, script};
use serde_json::{Value, json};

/// The name with a line break, and what each door says about it.
const BROKEN: &str = "EM\n6";
const REFUSAL: &str = "tool name 'EM\\n6' has a control character";
/// Each kind of control character that is not a plain line feed.
const OTHERS: [(&str, &str); 4] =
    [("EM\r6", "'EM\\r6'"), ("EM\t6", "'EM\\t6'"), ("EM\u{7}6", "'EM\\u{7}6'"), ("EM\u{85}6", "'EM\\u{85}6'")];
/// Names with no control character: they stay accepted.
const PLAIN: [&str; 3] = ["6 mm 4FL (rough) \"A\"", "Fräser Ø6", "刀具/6"];

fn mill() -> Tool {
    catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog tool")
}

/// The `[{name, definition}]` row array of one tool.
fn rows(name: &str) -> Value {
    json!([{ "name": name, "definition": project::tool_to_json(&mill()) }])
}

/// The same tool in the `.camtools` envelope.
fn envelope(name: &str) -> Value {
    json!({ "format": "camcraft-tools", "version": 1, "units": "mm", "tools": rows(name) })
}

pub(super) fn call(s: &mut Server, name: &str, args: Value) -> (bool, Value) {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = s.handle(&msg).expect("a reply");
    let r = &reply["result"];
    let err = r["isError"] == json!(true);
    (err, if err { r["content"][0]["text"].clone() } else { r["structuredContent"].clone() })
}

pub(super) fn server() -> Server {
    let mut s = Server::new();
    s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }));
    s
}

/// The refusal of an MCP call, with no tool left in the document.
fn refused(tool: &str, args: Value) -> String {
    let mut s = server();
    let (err, text) = call(&mut s, tool, args);
    let (_, job) = call(&mut s, "get_job", json!({}));
    assert!(err, "{tool} took the name: {text}");
    assert_eq!(job["tools"], json!([]), "the refusal left a tool");
    text.as_str().expect("text").to_owned()
}

/// A project file with one tool, renamed in the text to `name`.
fn project_with(name: &str) -> Value {
    let world = new_world();
    History::default().execute(&world, AddTool::new(&world, "T1", mill()).expect("add"));
    let mut file: Value = serde_json::from_str(&project::save_text(&world).expect("save")).expect("json");
    let row = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "T1").expect("T1");
    row["name"] = json!(name);
    file
}

#[test]
fn add_tool_refuses_a_control_character_in_the_words_of_the_rename() {
    let world = new_world();
    History::default().execute(&world, AddTool::new(&world, "T1", mill()).expect("add"));
    for (name, shown) in OTHERS.into_iter().chain([(BROKEN, "'EM\\n6'")]) {
        let added = AddTool::new(&world, name, mill()).err().expect("add refused").to_string();
        let renamed = RenameTool::new(&world, "T1", name).err().expect("rename refused").to_string();
        assert!(added.contains(&format!("tool name {shown} has a control character")), "{added}");
        assert_eq!(added, renamed);
    }
}

#[test]
fn mcp_add_tool_refuses_a_line_break_in_the_name() {
    let msg = refused("add_tool", json!({ "name": BROKEN, "catalog": "EM-0600-4FL" }));
    assert!(msg.contains(REFUSAL), "{msg}");
}

#[test]
fn a_library_parse_refuses_a_line_break_in_a_tool_name() {
    for text in [rows(BROKEN).to_string(), envelope(BROKEN).to_string()] {
        let msg = parse_tool_library(&text).expect_err("the library was read");
        assert_eq!(msg, REFUSAL);
    }
}

#[test]
fn a_file_import_refuses_a_line_break_and_lands_nothing() {
    let dir = tempfile::tempdir().expect("temp dir");
    for (file, text) in [("shop.camtools", envelope(BROKEN)), ("shop.json", rows(BROKEN))] {
        let path = dir.path().join(file);
        std::fs::write(&path, text.to_string()).expect("write");
        let msg = refused("import_tool_library", json!({ "path": path }));
        assert!(msg.contains(REFUSAL), "{file}: {msg}");
        let out = script::run(&format!("cam.importTools({})", json!(path)));
        assert!(!out.ok, "{file}: the script imported it: {:?}", out.result);
        assert!(out.errors.iter().any(|e| e.contains(REFUSAL)), "{file}: {:?}", out.errors);
    }
}

/// A machine table does not pass the library parse: `ImportTools` is its
/// check. XML states a line break as a character reference.
#[test]
fn a_machine_table_import_refuses_a_line_break_and_lands_nothing() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("mill.TCM");
    std::fs::write(
        &path,
        "<Hurco_Document Version=\"1.1\"><Tools><Tool Id=\"1\"><Name>EM&#10;6</Name><Number>4</Number>\
         <Diameter>6.0</Diameter><ToolLength>45.0</ToolLength><ShankDiameter>6.0</ShankDiameter>\
         <FluteLength>15.0</FluteLength><ToolType>14</ToolType><NumberOfFlutes>4</NumberOfFlutes>\
         </Tool></Tools></Hurco_Document>",
    )
    .expect("write");
    let msg = refused("import_tool_library", json!({ "path": path }));
    assert!(msg.contains(REFUSAL), "{msg}");
}

#[test]
fn a_project_load_refuses_a_line_break_and_says_what_to_fix() {
    let world = new_world();
    match project::open(&world, &project_with(BROKEN).to_string()) {
        Err(ProjectError::Corrupt(msg)) => {
            assert!(msg.contains(REFUSAL), "{msg}");
            assert!(msg.contains("in the tool and in each operation that uses it"), "what to fix: {msg}");
        }
        other => panic!("expected a Corrupt refusal, got {other:?}"),
    }
    assert!(model::find_by_name(&world, BROKEN).is_none(), "the refused file landed its tool");
    // The empty name keeps its own words.
    match project::open(&new_world(), &project_with("").to_string()) {
        Err(ProjectError::Corrupt(msg)) => assert!(msg.contains("a tool entity must be named"), "{msg}"),
        other => panic!("expected a Corrupt refusal, got {other:?}"),
    }
}

#[test]
fn a_name_with_no_control_character_enters_by_each_door() {
    for name in PLAIN {
        let world = new_world();
        AddTool::new(&world, name, mill()).expect("add");
        let read = parse_tool_library(&envelope(name).to_string()).expect("parse");
        assert_eq!(read[0].name, name);
        project::open(&world, &project_with(name).to_string()).expect("load");
        assert!(model::find_by_name(&world, name).is_some(), "{name} loaded");
    }
}
