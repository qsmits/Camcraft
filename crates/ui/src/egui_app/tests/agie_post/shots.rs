//! Flow slice 52f: evidence of the Agie road - the quality ask, the chosen
//! quality, the line of a 0.30 mm wire and the refused word's link in the
//! machine file editor. Opt-in: an ignored test that writes PNGs only when
//! `CAMCRAFT_52F_SHOTS_OUT` names a folder.
//! Gate map: evidence only; asserts nothing about the page.
//! Provenance: our own test over the built-in wire machine; no vendor material.

use egui::accesskit::Role;

use super::super::machines_pane::open_machines;
use super::super::setup_home_wire::{H, add_wire_contour};
use super::super::{CommandKind, Harness, Queryable, ShellUi, UiTarget, Vec2, frame};
use crate::egui_app::agie_ask::{ASK, KEEP, NOT_CHOSEN};
use crate::egui_app::machine_file_editor::{LOADED_REFUSED, MachineFileEditor};
use crate::state::SetupPage;
use camcraft_app::posting::{self, agie};

fn save(h: &mut H, out: &std::path::Path, name: &str) {
    h.run_steps(4);
    h.render().expect("render").save(out.join(format!("52f-{name}.png"))).expect("save image");
}

fn show(h: &mut H, label: &str) {
    if let Some(n) = h.query_all_by_label(label).next() {
        n.scroll_to_me();
    }
    h.run_steps(3);
}

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_52F_SHOTS_OUT"]
fn render_agie_road_evidence_52f() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_52F_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    let mut sh = ShellUi::blank();
    sh.state.session_prefs.library.default_machine = Some(posting::builtin_path("AGIECUT Classic 2S (template)"));
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, sh);
    h.run_steps(3);
    h.state_mut().state.run(CommandKind::NewDocument);
    let st = &mut h.state_mut().state;
    st.setup_groups.all = true;
    let name = camcraft_app::setup::active(&st.world).unwrap_or_default();
    crate::actions::target(st, UiTarget::SetupNode(name, SetupPage::Settings));
    h.run_steps(4);
    show(&mut h, ASK);
    save(&mut h, &out, "ask");

    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(NOT_CHOSEN)).click();
    h.run_steps(2);
    let words = agie::quality_words(agie::Quality::Ccb030);
    save(&mut h, &out, "ask-open");
    h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(words.as_str())).click();
    h.run_steps(3);
    h.state_mut().state.drain_actions();
    show(&mut h, KEEP);
    save(&mut h, &out, "chosen");

    let op = add_wire_contour(&mut h);
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddTool { name: "EDM-W030".into(), tool: camcraft_app::wire_tools::wire_tool(0.30) });
    crate::actions::target(st, UiTarget::Operation(op));
    st.op_groups.show_only(camcraft_app::operation::OpType::WireContour, crate::egui_app::op_tabs::SEC_FEEDS);
    st.op_tab = crate::egui_app::op_tabs::SEC_FEEDS;
    h.run_steps(4);
    h.state_mut().state.op_ui.tool = "EDM-W030".into();
    h.run_steps(4);
    show(&mut h, &crate::egui_app::agie_ask::wire_line("EDM-W030", 0.30));
    save(&mut h, &out, "wire030");

    // A hand-picked Fanuc over the Agie machine: the offer on the Setup home,
    // in a document of its own.
    let mut sh = ShellUi::blank();
    sh.state.session_prefs.library.default_machine = Some(posting::builtin_path("AGIECUT Classic 2S (template)"));
    let mut o = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, sh);
    o.run_steps(3);
    let st = &mut o.state_mut().state;
    st.run(CommandKind::NewDocument);
    st.run(CommandKind::ClearMachine);
    st.run(CommandKind::SelectPostNamed("Fanuc".into()));
    st.run(CommandKind::LoadBuiltinMachine("AGIECUT Classic 2S (template)".into()));
    st.setup_groups.all = true;
    let name = camcraft_app::setup::active(&st.world).unwrap_or_default();
    crate::actions::target(st, UiTarget::SetupNode(name, SetupPage::Settings));
    o.run_steps(4);
    show(&mut o, "Switch post");
    save(&mut o, &out, "offer");
    if let Some(n) = o.query_all_by_label("Switch post").next() {
        n.click();
    }
    o.run_steps(4);
    save(&mut o, &out, "offer-taken");

    // The machine file editor on a file with a refused value.
    let bad = r#"{
      "general": { "model": "BACKWARDS WIRE", "kind": "wire_edm" },
      "kinematics": { "default": { "units": { "length": "mm" }, "parts": [
        { "name": "X", "type": "linear", "travel": { "min": 10.0, "max": 5.0 } },
        { "name": "Y", "type": "linear" }
      ] } }
    }"#;
    let path = out.join("52f-bad.mch");
    std::fs::write(&path, bad).expect("write the fixture file");
    let draft = camcraft_app::machine::draft::MachineDraft::open(&camcraft_app::machine::library::MachineSource::File(path.clone()));
    let _ = std::fs::remove_file(&path);
    open_machines(&mut h);
    h.state_mut().state.machines_pane.editor = draft.ok().map(MachineFileEditor::new);
    h.run_steps(4);
    show(&mut h, LOADED_REFUSED);
    if let Some(n) = h.query_all_by_label(LOADED_REFUSED).next() {
        n.hover();
    }
    save(&mut h, &out, "library-link");
    if let Some(n) = h.query_all_by_label(LOADED_REFUSED).next() {
        n.click();
    }
    save(&mut h, &out, "library-link-row");
}
