//! throwaway evidence (not committed)
use super::*;
#[test]
fn shots_5952_menus() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let out = std::path::PathBuf::from("shots-5952");
    let _ = std::fs::create_dir_all(&out);
    let mk = || {
        let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(4);
        h
    };
    let mut h = mk();
    h.get_by_label("Browser: Contour1").click_secondary();
    h.run_steps(4);
    h.render().expect("render").save(out.join("final_op_menu.png")).expect("save");
    let mut h = mk();
    h.get_by_label("Browser: EM-0600-4FL").click_secondary();
    h.run_steps(4);
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Delete").last().expect("Delete").click();
    h.run_steps(4);
    h.render().expect("render").save(out.join("final_tool_menu.png")).expect("save");
    let mut h = mk();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.state_mut().state.pending.push_back(CommandKind::TagFixture { name: "Block".into(), setup: None });
    h.run_steps(4);
    h.get_by_label("Browser: Block").click_secondary();
    h.run_steps(4);
    h.get_by_label("Stop using as fixture").click();
    h.run_steps(4);
    h.render().expect("render").save(out.join("final_fixture_menu.png")).expect("save");
}
