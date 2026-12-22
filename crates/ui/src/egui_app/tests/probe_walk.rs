//! Reader's walk (throwaway): the first five minutes on a STEP part, with shots.
use std::path::Path;

use super::*;
use camcraft_app::operation::OpType;
use camcraft_app::tools::catalog;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

type H = Harness<'static, ShellUi>;

fn shot(h: &mut H, name: &str) {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("walk_shots");
    let _ = std::fs::create_dir_all(&out);
    h.run_steps(3);
    match h.render() {
        Ok(img) => img.save(out.join(format!("{name}.png"))).expect("save"),
        Err(e) => println!("WALK render failed {name}: {e}"),
    }
}

fn status(h: &H, what: &str) {
    println!("WALK {what}: status = {}", *h.state().state.status);
}

fn open_all(h: &mut H, kind: OpType, sec: usize) {
    let st = &mut h.state_mut().state;
    st.op_groups.show_only(kind, sec);
    st.op_tab = sec;
    h.run_steps(4);
}

fn tool_of(name: &str) -> camcraft_app::tools::Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool")
}

fn add(h: &mut H, kind: OpType, tool: &str) -> String {
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: tool.into(), tool: tool_of(tool) });
    h.state_mut().state.settle();
    crate::actions::add_operation(&mut h.state_mut().state, kind.ordinal());
    h.state_mut().state.settle();
    h.run_steps(4);
    let name = h.state().state.op_ui.name.clone();
    println!("WALK added {kind:?} as '{name}', tool now '{}'", h.state().state.op_ui.tool);
    name
}

fn dump(h: &H, tag: &str) {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties").rect();
    for n in h.query_all_by(|n| matches!(n.role(), Role::SpinButton | Role::CheckBox | Role::ComboBox | Role::Button | Role::TextInput)) {
        if pane.contains(n.rect().center()) {
            let a = n.accesskit_node();
            println!("WALK   {tag} {:?} '{}' = '{}'", a.role(), a.label().unwrap_or_default(), a.value().unwrap_or_default());
        }
    }
}

fn walk(part: &str, inch: bool, tag: &str) {
    let _gpu = crate::headless_gpu::gpu_guard();
    let mut sh = ShellUi::blank();
    sh.state.run(CommandKind::NewDocument);
    if inch {
        sh.state.run(CommandKind::SetUnits(Unit::Inches));
    }
    sh.state.pending.push_back(CommandKind::ImportFile(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(part)));
    sh.state.settle();
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, sh);
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Dark);
    h.run_steps(6);
    status(&h, "after import");
    h.state_mut().state.pending.push_back(CommandKind::StockFit { margin: 2.0, shape: 0 });
    h.state_mut().state.settle();
    h.run_steps(3);
    shot(&mut h, &format!("{tag}-01-imported"));
    for (kind, tool, label) in [
        (OpType::Face, "EM-1000-4FL", "face"),
        (OpType::Pocket, "EM-0600-4FL", "pocket"),
        (OpType::Drill, "DR-0600", "drill"),
        (OpType::Adaptive2D, "EM-0600-4FL", "adaptive"),
    ] {
        let name = add(&mut h, kind, tool);
        shot(&mut h, &format!("{tag}-{label}-1-new"));
        dump(&h, &format!("{label}-new"));
        for sec in [0usize, 1, 2, 3, 4] {
            if crate::egui_app::op_tabs::has_section(kind, sec) {
                open_all(&mut h, kind, sec);
                shot(&mut h, &format!("{tag}-{label}-2-sec{sec}"));
                dump(&h, &format!("{label}-sec{sec}"));
            }
        }
        h.state_mut().state.generate_operation(&name);
        h.state_mut().state.settle();
        h.run_steps(5);
        status(&h, &format!("{label} generated"));
        shot(&mut h, &format!("{tag}-{label}-3-generated"));
        match camcraft_app::posting::post_setup_unwritten(&h.state().state.world) {
            Ok(p) => println!("WALK {label}: posted {} lines\n{}", p.lines, p.program.lines().take(60).collect::<Vec<_>>().join("\n")),
            Err(e) => println!("WALK {label}: post refused: {e}"),
        }
    }
}

#[test]
fn walk_mm() {
    walk("Milling-test.step", false, "mm");
}
#[test]
fn walk_inch() {
    walk("Milling-test-inch.step", true, "inch");
}
