//! Reader's probe (throwaway): drive every number field and check box of a
//! kind's page in the window, apply, and print which document field moved.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::*;
use crate::egui_app::op_tabs::has_section;
use camcraft_app::operation::OpType;
use camcraft_app::units::Unit;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;
use serde_json::{Value, json};

type H = Harness<'static, ShellUi>;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn open(project: &str, inch: bool) -> H {
    let mut sh = ShellUi::blank();
    sh.state.pending.push_back(CommandKind::OpenProjectFile(root().join(project)));
    sh.state.settle();
    assert!(sh.state.project_path.is_some(), "{}", *sh.state.status);
    if inch {
        sh.state.pending.push_back(CommandKind::SetUnits(Unit::Inches));
        sh.state.settle();
    }
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, sh);
    h.run_steps(4);
    h
}

fn snap(h: &H, name: &str) -> Value {
    let w = &h.state().state.world;
    let o = model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).expect("the operation");
    let mut v = camcraft_app::project::params_to_json(&o.params);
    v["_tool"] = json!(o.tool);
    v["_coolant"] = json!(format!("{:?}", o.coolant));
    v["_spindle"] = json!(o.spindle_rpm);
    v["_area"] = json!(format!("{:?}", o.area));
    v
}

fn flat(v: &Value, p: String, out: &mut BTreeMap<String, String>) {
    match v {
        Value::Object(m) => m.iter().for_each(|(k, x)| flat(x, if p.is_empty() { k.clone() } else { format!("{p}.{k}") }, out)),
        Value::Array(a) => a.iter().enumerate().for_each(|(i, x)| flat(x, format!("{p}[{i}]"), out)),
        other => {
            out.insert(p, other.to_string());
        }
    }
}

fn diff(a: &Value, b: &Value) -> Vec<String> {
    let (mut x, mut y) = (BTreeMap::new(), BTreeMap::new());
    flat(a, String::new(), &mut x);
    flat(b, String::new(), &mut y);
    let mut out = Vec::new();
    for (k, v) in &y {
        if x.get(k) != Some(v) {
            out.push(format!("{k}: {} -> {v}", x.get(k).map_or("-", |s| s.as_str())));
        }
    }
    for k in x.keys().filter(|k| !y.contains_key(*k)) {
        out.push(format!("{k}: removed"));
    }
    out
}

fn show(h: &mut H, kind: OpType, name: &str, sec: usize) {
    let st = &mut h.state_mut().state;
    crate::actions::target(st, UiTarget::Operation(name.into()));
    st.pending.push_back(CommandKind::Select(Some(name.into())));
    st.op_groups.show_only(kind, sec);
    st.op_tab = sec;
    h.run_steps(5);
}

fn pane_rect(h: &H) -> egui::Rect {
    h.get_by_role_and_label(Role::Pane, "Properties").rect()
}

fn inventory(h: &H) -> Vec<(String, String, String, bool)> {
    let pane = pane_rect(h);
    h.query_all_by(|n| {
        matches!(n.role(), Role::SpinButton | Role::CheckBox | Role::ComboBox | Role::TextInput | Role::RadioButton | Role::Button | Role::Tab | Role::Switch)
    })
    .filter(|n| pane.contains(n.rect().center()))
    .map(|n| {
        (
            format!("{:?}", n.accesskit_node().role()),
            n.accesskit_node().label().map(|s| s.to_string()).unwrap_or_default(),
            n.accesskit_node().value().map(|s| s.to_string()).unwrap_or_default(),
            n.accesskit_node().toggled().is_some_and(|t| t == egui::accesskit::Toggled::True),
        )
    })
    .collect()
}

fn num(s: &str) -> Option<f64> {
    let t: String = s.trim().chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | ',')).collect();
    t.replace(',', ".").parse().ok()
}

fn apply(h: &mut H) {
    let enabled = h.query_all_by_role_and_label(Role::Button, "Apply").next().is_some_and(|b| !b.accesskit_node().is_disabled());
    if enabled {
        h.query_all_by_role_and_label(Role::Button, "Apply").next().expect("apply").click();
    }
    h.run_steps(4);
    h.state_mut().state.settle();
    h.run_steps(2);
}

fn type_in(h: &mut H, label: &str, text: &str) -> bool {
    let found = h.query_all_by_role_and_label(Role::SpinButton, label).next();
    let Some(n) = found else { return false };
    n.scroll_to_me();
    h.run_steps(1);
    let found = h.query_all_by_role_and_label(Role::SpinButton, label).next();
    let Some(n) = found else { return false };
    n.click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(1);
    let found = h.query_all_by_role_and_label(Role::SpinButton, label).next();
    let Some(n) = found else { return false };
    n.type_text(text);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(2);
    true
}

fn probe_kind(tag: &str, project: &str, name: &str, kind: OpType, inch: bool) {
    let mut h = open(project, inch);
    let mut seen: Vec<String> = Vec::new();
    println!("PROBE ==== {tag} {name} {kind:?} inch={inch}");
    println!("PROBE start-json {}", snap(&h, name));
    for sec in [0usize, 1, 2, 3, 4, 6] {
        if !has_section(kind, sec) {
            println!("PROBE section {sec}: none");
            continue;
        }
        show(&mut h, kind, name, sec);
        println!("PROBE section {sec} inventory:");
        for (role, label, value, on) in inventory(&h) {
            println!("PROBE   inv sec={sec} {role} '{label}' = '{value}' on={on}");
        }
        for _pass in 0..2 {
            let fields: Vec<(String, String, String)> = inventory(&h)
                .into_iter()
                .filter(|(r, l, _, _)| (r == "SpinButton" || r == "CheckBox") && !l.is_empty())
                .map(|(r, l, v, _)| (r, l, v))
                .collect();
            for (role, label, value) in fields {
                let key = format!("{sec}/{role}/{label}");
                if seen.contains(&key) {
                    continue;
                }
                seen.push(key);
                let before = snap(&h, name);
                if role == "SpinButton" {
                    let Some(v) = num(&value) else {
                        println!("PROBE sec={sec} SPIN '{label}' value '{value}' not parsed");
                        continue;
                    };
                    let t = if v == 0.0 { 0.5 } else { (v * 1.5 * 1000.0).round() / 1000.0 };
                    if !type_in(&mut h, &label, &format!("{t}")) {
                        println!("PROBE sec={sec} SPIN '{label}' vanished before typing");
                        continue;
                    }
                    apply(&mut h);
                    let after = snap(&h, name);
                    println!("PROBE sec={sec} SPIN '{label}' shown {value} typed {t} -> {:?} | status: {}", diff(&before, &after), *h.state().state.status);
                } else {
                    let found = h.query_all_by_role_and_label(Role::CheckBox, &label).next();
                    if let Some(n) = found {
                        n.scroll_to_me();
                    }
                    h.run_steps(1);
                    let found = h.query_all_by_role_and_label(Role::CheckBox, &label).next();
                    let Some(n) = found else {
                        println!("PROBE sec={sec} CHECK '{label}' vanished");
                        continue;
                    };
                    n.click();
                    h.run_steps(3);
                    apply(&mut h);
                    let after = snap(&h, name);
                    println!("PROBE sec={sec} CHECK '{label}' was '{value}' -> {:?} | status: {}", diff(&before, &after), *h.state().state.status);
                }
            }
        }
    }
    println!("PROBE end-json {}", snap(&h, name));
    h.state_mut().state.generate_operation(name);
    h.state_mut().state.settle();
    h.run_steps(3);
    println!("PROBE generate status: {}", *h.state().state.status);
    match camcraft_app::posting::post_setup_unwritten(&h.state().state.world) {
        Ok(p) => println!("PROBE posted {} lines", p.lines),
        Err(e) => println!("PROBE post refused: {e}"),
    }
}

const FIRST: &str = "examples/catalog/2d/first-part/first-part.camproj";
const ADAPT: &str = "examples/catalog/2d/adaptive-pocket/adaptive-pocket.camproj";

#[test]
fn probe_face() {
    probe_kind("first-part", FIRST, "Face1", OpType::Face, false);
}
#[test]
fn probe_pocket() {
    probe_kind("first-part", FIRST, "2D Pocket1", OpType::Pocket, false);
}
#[test]
fn probe_drill() {
    probe_kind("first-part", FIRST, "Drill1", OpType::Drill, false);
}
#[test]
fn probe_adaptive() {
    probe_kind("adaptive-pocket", ADAPT, "Adaptive rough", OpType::Adaptive2D, false);
}
#[test]
fn probe_face_inch() {
    probe_kind("first-part", FIRST, "Face1", OpType::Face, true);
}
#[test]
fn probe_pocket_inch() {
    probe_kind("first-part", FIRST, "2D Pocket1", OpType::Pocket, true);
}
#[test]
fn probe_drill_inch() {
    probe_kind("first-part", FIRST, "Drill1", OpType::Drill, true);
}
#[test]
fn probe_adaptive_inch() {
    probe_kind("adaptive-pocket", ADAPT, "Adaptive rough", OpType::Adaptive2D, true);
}

/// A project that main wrote opens on the pages and saves back unchanged.
#[test]
fn probe_roundtrip() {
    for (project, ops) in [(FIRST, vec![("Face1", OpType::Face), ("2D Pocket1", OpType::Pocket), ("Drill1", OpType::Drill)]), (ADAPT, vec![("Adaptive rough", OpType::Adaptive2D), ("Pocket finish", OpType::Pocket)])] {
        let mut h = open(project, false);
        let dir = std::env::temp_dir();
        let a = dir.join(format!("probe-rt-a-{}.camproj", std::process::id()));
        let b = dir.join(format!("probe-rt-b-{}.camproj", std::process::id()));
        h.state_mut().state.pending.push_back(CommandKind::SaveProjectFile(a.clone()));
        h.state_mut().state.settle();
        for (name, kind) in &ops {
            for sec in [0usize, 1, 2, 3, 4, 6] {
                if has_section(*kind, sec) {
                    show(&mut h, *kind, name, sec);
                }
            }
        }
        // leave the page, then save
        h.state_mut().state.pending.push_back(CommandKind::Select(None));
        h.state_mut().state.settle();
        h.run_steps(3);
        h.state_mut().state.pending.push_back(CommandKind::SaveProjectFile(b.clone()));
        h.state_mut().state.settle();
        let orig = std::fs::read(root().join(project)).expect("orig");
        let (ba, bb) = (std::fs::read(&a).expect("a"), std::fs::read(&b).expect("b"));
        println!("PROBE roundtrip {project}: original==save-before-pages {} ; save-before==save-after-pages {} ; sizes {} {} {}", orig == ba, ba == bb, orig.len(), ba.len(), bb.len());
        let _ = (std::fs::remove_file(a), std::fs::remove_file(b));
    }
}
